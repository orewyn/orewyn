//! Where the ticks begin and end, so that the edge writes what one tick sends a client at once
//! ([ADR-0325](../../../../../docs/adr/ADR-0325-a-tick-s-packets-leave-in-one-write.md)).

use tokio::sync::watch;

use super::{EdgeEvents, EdgeLink};

impl EdgeLink {
    /// A count that is odd while a tick runs and changes when it ends. On an instance without
    /// a tick loop of its own, such as a proxy, it stays even.
    #[must_use]
    pub fn ticks(&self) -> watch::Receiver<u64> {
        self.acts.ticking.subscribe()
    }
}

impl EdgeEvents {
    /// A tick starts: what it queues for a client may wait for [`EdgeEvents::tick_ended`].
    pub fn tick_began(&self) {
        self.acts.ticking.send_modify(|t| *t |= 1);
    }

    /// The tick is over: every command of it is queued.
    pub fn tick_ended(&self) {
        self.acts.ticking.send_modify(|t| *t = (*t | 1) + 1);
    }
}
