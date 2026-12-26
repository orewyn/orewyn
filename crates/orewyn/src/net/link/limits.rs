//! The limits and timeouts of a link.

use std::time::Duration;

/// No link takes a frame over this, whatever [`Limits::max_frame`] says.
pub const HARD_MAX_FRAME: usize = 16 * 1024 * 1024;

/// Limits and timeouts. Values out of range are clamped, so every link is
/// bounded. Both ends of a link should use the same `idle_timeout`.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Longest message, at most [`HARD_MAX_FRAME`].
    pub max_frame: usize,
    /// Messages that each queue (sending and receiving) holds.
    pub queue_len: usize,
    /// Bytes that each queue holds, at least `max_frame`.
    pub queue_bytes: usize,
    /// Time for TCP connect, TLS and the version handshake together.
    pub handshake_timeout: Duration,
    /// Time for one write before the peer counts as too slow.
    pub write_timeout: Duration,
    /// A link with nothing from the peer for this long is dead. Keep-alives
    /// go out three times as often.
    pub idle_timeout: Duration,
    /// Connections that a listener holds in the handshake at once.
    pub max_pending: usize,
    /// Of [`Limits::max_pending`], the most for one IPv4 address or IPv6 `/64`.
    pub max_pending_per_address: usize,
    /// Links that a listener holds open at once.
    pub max_links: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_frame: 8 * 1024 * 1024,
            queue_len: 1024,
            queue_bytes: 16 * 1024 * 1024,
            handshake_timeout: Duration::from_secs(10),
            write_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(30),
            max_pending: 16,
            max_pending_per_address: 4,
            max_links: 64,
        }
    }
}

impl Limits {
    pub(crate) fn clamped(mut self) -> Self {
        self.max_frame = self.max_frame.clamp(1, HARD_MAX_FRAME);
        self.queue_len = self.queue_len.clamp(1, 1 << 20);
        // The byte budget is a semaphore with `u32` acquisitions.
        self.queue_bytes = self.queue_bytes.clamp(self.max_frame, u32::MAX as usize);
        self.idle_timeout = self.idle_timeout.max(Duration::from_millis(30));
        self.max_pending = self.max_pending.clamp(1, 1 << 16);
        self.max_pending_per_address = self.max_pending_per_address.clamp(1, self.max_pending);
        self.max_links = self.max_links.clamp(1, 1 << 16);
        self
    }
}
