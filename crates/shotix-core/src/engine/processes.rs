//! The browser processes of runs in progress, for a host that may have to
//! end them without waiting for the run (the app being terminated).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long removing a profile waits for its browser to exit.
pub(crate) const EXIT_WAIT: Duration = Duration::from_secs(2);
/// How often `wait_for_exit` asks.
const EXIT_POLL: Duration = Duration::from_millis(20);
/// Removing a profile is tried this often, this far apart: helper processes
/// of the browser may still hold or write files in it for a moment.
const REMOVE_ATTEMPTS: u32 = 10;
const REMOVE_PAUSE: Duration = Duration::from_millis(100);

/// Waits until `exited` holds, at most `limit`. Returns whether it did.
pub(crate) fn wait_for_exit(mut exited: impl FnMut() -> bool, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if exited() {
            return true;
        }
        let now = Instant::now();
        if now >= deadline {
            return false;
        }
        std::thread::sleep(EXIT_POLL.min(deadline - now));
    }
}

/// Removes a browser's profile folder, retrying briefly while it cannot be
/// removed or files reappear in it. Call it once the browser has exited.
/// Returns whether the folder is gone.
pub(crate) fn remove_profile(profile: &Path) -> bool {
    for attempt in 1..=REMOVE_ATTEMPTS {
        // A failure shows in the check below.
        let _ = std::fs::remove_dir_all(profile);
        if std::fs::symlink_metadata(profile).is_err() {
            return true;
        }
        if attempt < REMOVE_ATTEMPTS {
            std::thread::sleep(REMOVE_PAUSE);
        }
    }
    false
}

/// The browsers that runs have started and not yet shut down, with their
/// throwaway profiles. A run shuts its browser down itself, also when
/// cancelled; this is for when the process ends before the run can.
#[derive(Clone, Debug, Default)]
pub struct BrowserProcesses {
    /// Process id → profile folder.
    inner: Arc<Mutex<BTreeMap<u32, PathBuf>>>,
}

impl BrowserProcesses {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<u32, PathBuf>> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The process ids of the browsers running now.
    pub fn pids(&self) -> Vec<u32> {
        self.lock().keys().copied().collect()
    }

    /// Records a browser until the returned registration is dropped.
    pub(crate) fn register(&self, pid: u32, profile: PathBuf) -> Registration {
        self.lock().insert(pid, profile);
        Registration {
            processes: self.clone(),
            pid,
        }
    }

    /// Kills every browser still recorded and removes its profile once it
    /// has exited. Child processes of a browser exit with it. For the last
    /// moments of a process: it waits at most `EXIT_WAIT` for the exits, and
    /// briefly for each removal (see `remove_profile`).
    pub fn kill_all(&self) {
        let browsers = std::mem::take(&mut *self.lock());
        for &pid in browsers.keys() {
            kill(pid);
        }
        wait_for_exit(|| browsers.keys().all(|&pid| has_exited(pid)), EXIT_WAIT);
        for profile in browsers.values() {
            remove_profile(profile);
        }
    }
}

/// A recorded browser; dropping it (the session ended) forgets the browser.
#[derive(Debug)]
pub(crate) struct Registration {
    processes: BrowserProcesses,
    pid: u32,
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.processes.lock().remove(&self.pid);
    }
}

#[cfg(unix)]
fn kill(pid: u32) {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return;
    };
    // SAFETY: `kill` only sends a signal; a process that is already gone
    // makes it fail with ESRCH, which changes nothing.
    unsafe {
        libc::kill(pid, libc::SIGKILL);
    }
}

/// Whether the process `pid` has exited. A child of this process counts once
/// it has exited, before it is reaped; it is not reaped here, so its owner can
/// still wait for it.
#[cfg(unix)]
fn has_exited(pid: u32) -> bool {
    // `id_t` is `u32` on macOS and Linux.
    let id: libc::id_t = pid;
    // SAFETY: `siginfo_t` is plain data, for which all zeroes is valid.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    // SAFETY: `waitid` writes only into `info`; WNOWAIT leaves the child
    // waitable and WNOHANG returns at once.
    let own_child = unsafe {
        libc::waitid(
            libc::P_PID,
            id,
            &mut info,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        )
    } == 0;
    if own_child {
        // SAFETY: filled in by `waitid`; without a state change it leaves the
        // zeroed pid.
        return unsafe { info.si_pid() } != 0;
    }
    // Not a child of this process: it has exited once no signal reaches it.
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return true;
    };
    // SAFETY: signal 0 only checks that the process exists.
    let failed = unsafe { libc::kill(pid, 0) } != 0;
    failed && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

/// `taskkill /F` returns once the processes are terminated; the retries of
/// `remove_profile` cover the moment until their files are closed.
#[cfg(windows)]
fn has_exited(_pid: u32) -> bool {
    true
}

#[cfg(windows)]
fn kill(pid: u32) {
    use std::os::windows::process::CommandExt;
    /// No console window for the helper.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // `/T` ends the browser's child processes too.
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn kill_all_kills_registered_processes_and_removes_their_profiles() {
        use std::os::unix::process::ExitStatusExt;

        let processes = BrowserProcesses::default();
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let profile = tempfile::Builder::new()
            .prefix("shotix-profile-")
            .tempdir()
            .unwrap()
            .keep();
        let registration = processes.register(child.id(), profile.clone());
        assert_eq!(processes.pids(), vec![child.id()]);

        processes.kill_all();
        // kill_all waited for the exit before it removed the profile.
        assert!(child.try_wait().unwrap().is_some(), "still running");
        assert_eq!(child.wait().unwrap().signal(), Some(9));
        assert!(!profile.exists(), "profile left behind");
        assert!(processes.pids().is_empty());
        drop(registration);
    }

    #[test]
    fn waiting_for_an_exit_is_bounded() {
        let started = std::time::Instant::now();
        assert!(!wait_for_exit(|| false, Duration::from_millis(200)));
        let waited = started.elapsed();
        assert!(waited >= Duration::from_millis(200), "{waited:?}");
        assert!(waited < Duration::from_secs(1), "{waited:?}");

        let mut polls = 0;
        assert!(wait_for_exit(
            || {
                polls += 1;
                polls == 3
            },
            EXIT_WAIT
        ));
        assert_eq!(polls, 3);
        assert_eq!(EXIT_WAIT, Duration::from_secs(2));
    }

    #[test]
    fn a_profile_is_removed_once_its_helpers_stop_writing() {
        // A helper process that still writes after the browser has gone makes
        // a single removal fail or leave files behind.
        let profile = tempfile::Builder::new()
            .prefix("shotix-profile-")
            .tempdir()
            .unwrap()
            .keep();
        let dir = profile.clone();
        let helper = std::thread::spawn(move || {
            let until = std::time::Instant::now() + Duration::from_millis(250);
            let mut n = 0;
            while std::time::Instant::now() < until {
                // Stops writing once the profile folder is gone. `create_dir`
                // (not `create_dir_all`) never recreates the profile folder
                // itself: with that gone it fails, and so does the write.
                let default = dir.join("Default");
                let made = match std::fs::create_dir(&default) {
                    Err(e) => e.kind() == std::io::ErrorKind::AlreadyExists,
                    Ok(()) => true,
                };
                if !made || std::fs::write(default.join(n.to_string()), b"x").is_err() {
                    break;
                }
                n += 1;
            }
        });
        std::thread::sleep(Duration::from_millis(20));
        let removed = remove_profile(&profile);
        helper.join().unwrap();
        assert!(removed, "profile left behind");
        // Removed after the helper stopped, so it stays gone.
        assert!(!profile.exists(), "profile left behind");
        // A profile that is gone already is fine.
        assert!(remove_profile(&profile));
    }

    #[test]
    fn a_finished_session_is_forgotten() {
        let processes = BrowserProcesses::default();
        let a = processes.register(1001, "/tmp/a".into());
        let b = processes.register(1002, "/tmp/b".into());
        drop(a);
        assert_eq!(processes.pids(), vec![1002]);
        drop(b);
        assert!(processes.pids().is_empty());
    }
}
