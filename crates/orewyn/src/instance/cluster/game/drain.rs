//! Moving the players off a game instance before it stops: it asks each proxy
//! to take them and waits until they are gone
//! ([ADR-0489](../../../../../docs/adr/ADR-0489-a-stopping-instance-drains.md)).

use std::time::Duration;

use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use tokio_util::task::task_tracker::TaskTrackerToken;

use super::super::protocol::{self, ToProxy};
use super::send::send;
use crate::net::link::LinkSender;

/// The longest that a stop waits for the proxies to take the players.
const WITHIN: Duration = Duration::from_secs(10);

/// The drain of a game instance. Clones share one; a new one has no links, so
/// an instance that no proxy joins is drained at once.
#[derive(Clone, Default)]
pub(crate) struct Drain {
    start: CancellationToken,
    /// The links that still have players.
    busy: TaskTracker,
}

impl Drain {
    /// Asks the proxies to take the players, and waits until they have.
    pub(crate) async fn run(&self) {
        self.start.cancel();
        self.busy.close();
        if tokio::time::timeout(WITHIN, self.busy.wait())
            .await
            .is_err()
        {
            tracing::warn!("some players were not moved within {WITHIN:?}");
        }
    }

    /// The part of one link.
    pub(super) fn link(&self) -> Leaving {
        Leaving {
            start: self.start.clone(),
            busy: Some(self.busy.token()),
            told: false,
            asked: false,
        }
    }
}

/// Where one link is in a drain.
pub(super) struct Leaving {
    start: CancellationToken,
    /// Held while the link may have players to give up.
    busy: Option<TaskTrackerToken>,
    /// Whether the proxy was asked.
    told: bool,
    /// Whether the request was sent.
    asked: bool,
}

impl Leaving {
    /// Whether the instance takes no player any more.
    pub(super) fn started(&self) -> bool {
        self.start.is_cancelled()
    }

    /// Whether the proxy has been sent the request, so that what follows
    /// reaches it after that.
    pub(super) const fn asked(&self) -> bool {
        self.asked
    }

    /// Waits for the drain, until the proxy of this link was asked once.
    pub(super) async fn due(&self) {
        if self.told {
            std::future::pending::<()>().await;
        }
        self.start.cancelled().await;
    }

    /// Asks the proxy to take its players. One of a release before cannot read
    /// the request: it moves them when the link ends, as players of a lost instance.
    pub(super) async fn ask(&mut self, sender: &LinkSender) {
        self.told = true;
        // A link that is gone ends the reading too.
        self.asked = sender.version() >= protocol::DRAINING
            && send(sender, &ToProxy::Draining).await.is_ok();
        if !self.asked {
            self.busy = None;
        }
    }

    /// Lets the instance stop once the link that was asked has no player left.
    pub(super) fn settle(&mut self, empty: bool) {
        if self.told && empty {
            self.busy = None;
        }
    }
}
