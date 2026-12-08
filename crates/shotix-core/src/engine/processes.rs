//! The browser processes of runs in progress, for a host that may have to
//! end them without waiting for the run (the app being terminated).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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

    /// Kills every browser still recorded and removes its profile. Child
    /// processes of a browser exit with it. For the last moments of a
    /// process: nothing is waited for beyond the kill itself.
    pub fn kill_all(&self) {
        let browsers = std::mem::take(&mut *self.lock());
        for (pid, profile) in browsers {
            kill(pid);
            let _ = std::fs::remove_dir_all(profile);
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
        assert_eq!(child.wait().unwrap().signal(), Some(9));
        assert!(!profile.exists(), "profile left behind");
        assert!(processes.pids().is_empty());
        drop(registration);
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
