//! Network idle detection: no request in flight for a quiet period
//! (Playwright's `networkidle`).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chromiumoxide::Page;
use chromiumoxide::cdp::browser_protocol::network::{
    EventLoadingFailed, EventLoadingFinished, EventRequestWillBeSent,
};
use futures_util::StreamExt;
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// Requests in flight and the moment that set last changed.
///
/// Start and end events reach the tracker through separate listeners, so an end
/// can be seen before its start. Ended ids are remembered (a request id is never
/// reused within a page) so such a late start does not count as in flight.
#[derive(Debug)]
pub(crate) struct InFlight {
    requests: HashSet<String>,
    ended: HashSet<String>,
    last_change: Instant,
}

impl InFlight {
    pub(crate) fn new(now: Instant) -> Self {
        InFlight {
            requests: HashSet::new(),
            ended: HashSet::new(),
            last_change: now,
        }
    }

    /// A redirect reuses its request id, so a repeated start is no new request.
    /// A start seen after its end is ignored.
    pub(crate) fn started(&mut self, id: &str, now: Instant) {
        if !self.ended.contains(id) {
            self.requests.insert(id.to_string());
            self.last_change = now;
        }
    }

    /// Every end counts as activity; it may precede its start.
    pub(crate) fn ended(&mut self, id: &str, now: Instant) {
        self.requests.remove(id);
        self.ended.insert(id.to_string());
        self.last_change = now;
    }

    /// True when nothing has been in flight for at least `quiet`.
    pub(crate) fn is_idle(&self, now: Instant, quiet: Duration) -> bool {
        self.requests.is_empty() && now.duration_since(self.last_change) >= quiet
    }
}

enum NetEvent {
    Started(String),
    Ended(String),
}

/// Follows a page's requests from creation until it is dropped.
pub(crate) struct NetworkIdle {
    state: Arc<Mutex<InFlight>>,
    task: JoinHandle<()>,
}

impl NetworkIdle {
    pub(crate) async fn watch(page: &Page) -> chromiumoxide::Result<Self> {
        let started = page
            .event_listener::<EventRequestWillBeSent>()
            .await?
            .map(|e| NetEvent::Started(e.request_id.inner().clone()));
        let finished = page
            .event_listener::<EventLoadingFinished>()
            .await?
            .map(|e| NetEvent::Ended(e.request_id.inner().clone()));
        let failed = page
            .event_listener::<EventLoadingFailed>()
            .await?
            .map(|e| NetEvent::Ended(e.request_id.inner().clone()));
        let mut events =
            futures_util::stream::select_all([started.boxed(), finished.boxed(), failed.boxed()]);

        let state = Arc::new(Mutex::new(InFlight::new(Instant::now())));
        let tracked = state.clone();
        let task = tokio::spawn(async move {
            while let Some(event) = events.next().await {
                let mut s = tracked.lock().unwrap();
                match event {
                    NetEvent::Started(id) => s.started(&id, Instant::now()),
                    NetEvent::Ended(id) => s.ended(&id, Instant::now()),
                }
            }
        });
        Ok(NetworkIdle { state, task })
    }

    /// Returns once the page has been idle for `quiet`, or after `max` at the latest.
    pub(crate) async fn wait(&self, quiet: Duration, max: Duration) {
        let deadline = Instant::now() + max;
        loop {
            let now = Instant::now();
            if now >= deadline || self.state.lock().unwrap().is_idle(now, quiet) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50).min(deadline - now)).await;
        }
    }
}

impl Drop for NetworkIdle {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: Duration = Duration::from_millis(500);

    #[test]
    fn idle_after_quiet_period_without_requests() {
        let t0 = Instant::now();
        let s = InFlight::new(t0);
        assert!(!s.is_idle(t0 + Duration::from_millis(499), QUIET));
        assert!(s.is_idle(t0 + QUIET, QUIET));
    }

    #[test]
    fn busy_while_a_request_is_in_flight() {
        let t0 = Instant::now();
        let mut s = InFlight::new(t0);
        s.started("1", t0);
        assert!(!s.is_idle(t0 + Duration::from_secs(10), QUIET));
        s.ended("1", t0 + Duration::from_secs(10));
        assert!(!s.is_idle(t0 + Duration::from_millis(10_400), QUIET));
        assert!(s.is_idle(t0 + Duration::from_millis(10_500), QUIET));
    }

    #[test]
    fn end_seen_before_its_start_does_not_leak() {
        // Start and end come through separate event streams and may be reordered.
        let t0 = Instant::now();
        let mut s = InFlight::new(t0);
        s.ended("1", t0);
        s.started("1", t0 + Duration::from_millis(1));
        assert!(s.is_idle(t0 + Duration::from_millis(501), QUIET));
    }

    #[test]
    fn end_before_both_redirect_starts_does_not_leak() {
        let t0 = Instant::now();
        let mut s = InFlight::new(t0);
        s.ended("1", t0);
        s.started("1", t0);
        s.started("1", t0);
        assert!(s.is_idle(t0 + QUIET, QUIET));
    }

    #[test]
    fn redirect_reuses_its_id() {
        let t0 = Instant::now();
        let mut s = InFlight::new(t0);
        s.started("1", t0);
        s.started("1", t0 + Duration::from_millis(100));
        s.ended("1", t0 + Duration::from_millis(200));
        assert!(s.is_idle(t0 + Duration::from_millis(700), QUIET));
    }

    #[test]
    fn an_end_without_a_start_is_still_network_activity() {
        // It may be a request whose start has not been seen yet.
        let t0 = Instant::now();
        let mut s = InFlight::new(t0);
        s.ended("unknown", t0 + Duration::from_millis(600));
        assert!(!s.is_idle(t0 + Duration::from_millis(700), QUIET));
        assert!(s.is_idle(t0 + Duration::from_millis(1100), QUIET));
    }
}
