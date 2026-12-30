//! What the management protocol knows of the instance without asking the
//! kernel: whether it has started, and the heartbeat interval. One task sends
//! the notifications that come from time: the heartbeat and the activity.

use crate::clock::{self, Clock};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::model::Notice;
use crate::model::access::Notices;
use tokio::sync::{broadcast, watch};
use tokio_util::sync::CancellationToken;

/// The fewest seconds between two `activity` notifications, as in vanilla.
const ACTIVITY_EVERY: Duration = Duration::from_secs(30);

/// Shared by the listener, its clients and the instance.
pub(crate) struct Control {
    started: AtomicBool,
    /// Seconds between two status heartbeats; 0 or less for none.
    heartbeat: watch::Sender<i32>,
    /// [`ACTIVITY_EVERY`], shorter in a test.
    activity_every: Duration,
    pub(super) clock: Arc<dyn Clock>,
}

impl Control {
    pub(crate) fn new(heartbeat: i32, clock: Arc<dyn Clock>) -> Self {
        Self {
            started: AtomicBool::new(false),
            heartbeat: watch::Sender::new(heartbeat),
            activity_every: ACTIVITY_EVERY,
            clock,
        }
    }

    pub(crate) fn started(&self) -> bool {
        self.started.load(Ordering::Acquire)
    }

    pub(crate) fn set_started(&self) {
        self.started.store(true, Ordering::Release);
    }

    pub(crate) fn heartbeat(&self) -> i32 {
        *self.heartbeat.borrow()
    }

    /// Changes the interval; the next heartbeat is a whole interval from now.
    pub(crate) fn set_heartbeat(&self, seconds: i32) {
        self.heartbeat.send_replace(seconds);
    }

    fn period(seconds: i32) -> Option<Duration> {
        let seconds = u64::try_from(seconds).ok().filter(|s| *s > 0)?;
        Some(Duration::from_secs(seconds))
    }

    /// The wait until `due`, for the clock of the instance.
    fn left(&self, due: Option<Instant>) -> Duration {
        due.map_or(Duration::ZERO, |due| {
            due.saturating_duration_since(self.clock.now())
        })
    }

    /// Sends the heartbeats and the activity until `stop` is cancelled.
    pub(crate) async fn run(&self, notices: Notices, stop: CancellationToken) {
        let mut heartbeat = self.heartbeat.subscribe();
        let mut heard = notices.subscribe();
        let mut beat = Self::period(*heartbeat.borrow_and_update()).map(|p| self.clock.now() + p);
        // When the next activity may be sent, and whether one waits for that.
        let (mut quiet_until, mut waiting) = (self.clock.now(), false);
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                Ok(()) = heartbeat.changed() => {
                    let period = Self::period(*heartbeat.borrow_and_update());
                    beat = period.map(|p| self.clock.now() + p);
                }
                () = clock::sleep(self.left(beat)), if beat.is_some() => {
                    notices.send(vec![Notice::Heartbeat]);
                    let period = Self::period(self.heartbeat());
                    beat = beat.zip(period).map(|(at, p)| at + p);
                }
                () = clock::sleep(self.left(Some(quiet_until))), if waiting => {
                    notices.send(vec![Notice::Activity]);
                    (quiet_until, waiting) = (self.clock.now() + self.activity_every, false);
                }
                change = heard.recv() => match change {
                    Ok(change) => waiting |= change.contains(&Notice::LoginAttempt),
                    // A login may be among those missed.
                    Err(broadcast::error::RecvError::Lagged(_)) => waiting = true,
                    Err(broadcast::error::RecvError::Closed) => return,
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::SystemClock;
    use crate::model::access::Change;

    /// The next activity notification, and how long after `since` it came.
    async fn activity(rx: &mut broadcast::Receiver<Change>, since: Instant) -> Duration {
        loop {
            if rx.recv().await.unwrap().contains(&Notice::Activity) {
                return SystemClock.since(since);
            }
        }
    }

    #[tokio::test]
    async fn logins_soon_after_one_another_make_one_more_activity() {
        let every = Duration::from_millis(500);
        let (notices, stop) = (Notices::default(), CancellationToken::new());
        let mut rx = notices.subscribe();
        let control = Arc::new(Control {
            activity_every: every,
            ..Control::new(0, Arc::new(SystemClock))
        });
        let run = {
            let (control, notices, stop) = (Arc::clone(&control), notices.clone(), stop.clone());
            tokio::spawn(async move { control.run(notices, stop).await })
        };
        // The task subscribes when it first runs.
        tokio::task::yield_now().await;
        let start = SystemClock.now();
        notices.send(vec![Notice::LoginAttempt]);
        assert!(activity(&mut rx, start).await < every);
        notices.send(vec![Notice::LoginAttempt]);
        notices.send(vec![Notice::LoginAttempt]);
        assert!(activity(&mut rx, start).await >= every);
        let more = tokio::time::timeout(every * 3, activity(&mut rx, start)).await;
        assert!(more.is_err(), "nothing happened since");
        stop.cancel();
        run.await.unwrap();
    }
}
