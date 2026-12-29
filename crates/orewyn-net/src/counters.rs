//! Packet and byte counters
//! ([ADR-0542](../../../docs/adr/ADR-0542-metrics-are-opentelemetry-instruments.md)).
//!
//! Each thread counts into its own atomics, which are registered once and
//! summed by [`snapshot`], so that no hot path touches a shared counter.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// The counters at one moment, summed over all threads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// Frames read.
    pub packets_in: u64,
    /// Bytes read from sockets.
    pub bytes_in: u64,
    /// Frames written.
    pub packets_out: u64,
    /// Bytes written to sockets.
    pub bytes_out: u64,
    /// Writes of queued packets to clients in play.
    pub writes_out: u64,
}

#[derive(Default)]
struct Local {
    packets_in: AtomicU64,
    bytes_in: AtomicU64,
    packets_out: AtomicU64,
    bytes_out: AtomicU64,
    writes_out: AtomicU64,
}

static ALL: Mutex<Vec<Arc<Local>>> = Mutex::new(Vec::new());

thread_local! {
    static LOCAL: Arc<Local> = {
        let local = Arc::new(Local::default());
        if let Ok(mut all) = ALL.lock() {
            all.push(Arc::clone(&local));
        }
        local
    };
}

/// Adds to one counter of this thread.
fn add(counter: fn(&Local) -> &AtomicU64, by: u64) {
    let _ = LOCAL.try_with(|l| counter(l).fetch_add(by, Relaxed));
}

pub(crate) fn read(bytes: usize) {
    add(|l| &l.bytes_in, bytes as u64);
}

pub(crate) fn frame_in() {
    add(|l| &l.packets_in, 1);
}

/// Counts the frames of `queued`, which holds them one after another, before encryption.
pub(crate) fn frames_out(mut queued: &[u8]) {
    let mut frames = 0;
    while let crate::net::varint::Read::Done(length, prefix) = crate::net::varint::read(queued, 5) {
        let end = prefix.saturating_add(usize::try_from(length).unwrap_or(usize::MAX));
        queued = queued.get(end..).unwrap_or_default();
        frames += 1;
    }
    add(|l| &l.packets_out, frames);
}

pub(crate) fn written(bytes: usize) {
    add(|l| &l.bytes_out, bytes as u64);
}

/// Counts a write of queued packets to a client.
pub fn write_out() {
    add(|l| &l.writes_out, 1);
}

/// The counters, summed over all threads.
#[must_use]
pub fn snapshot() -> Snapshot {
    let mut s = Snapshot::default();
    if let Ok(all) = ALL.lock() {
        for l in all.iter() {
            s.packets_in += l.packets_in.load(Relaxed);
            s.bytes_in += l.bytes_in.load(Relaxed);
            s.packets_out += l.packets_out.load(Relaxed);
            s.bytes_out += l.bytes_out.load(Relaxed);
            s.writes_out += l.writes_out.load(Relaxed);
        }
    }
    s
}
