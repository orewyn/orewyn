//! Holding back what is sent, so that many packets leave in one write
//! ([ADR-0325](../../../../docs/adr/ADR-0325-a-tick-s-packets-leave-in-one-write.md)).

use super::Io;
use crate::edge::error::EdgeError;

/// The most bytes that are held back: a burst must not grow the buffer without a bound.
const MOST_HELD: usize = 64 * 1024;

impl<S> Io<S> {
    /// Until [`Io::release`], [`Io::send`] and [`Io::flush`] only queue, however often the
    /// code that runs meanwhile calls them.
    pub(crate) const fn hold(&mut self) {
        self.held = true;
    }

    /// Ends [`Io::hold`]. The packets stay queued until the next [`Io::flush`].
    pub(crate) const fn release(&mut self) {
        self.held = false;
    }

    /// Writes the queued packets in one write, unless they are held back.
    pub(crate) async fn flush(&mut self) -> Result<(), EdgeError> {
        let queued = self.conn.queued();
        if queued == 0 || (self.held && queued < MOST_HELD) {
            return Ok(());
        }
        self.conn.flush().await?;
        crate::net::counters::write_out();
        Ok(())
    }
}
