//! Packet and byte counters, behind the `metrics` feature
//! ([ADR 0062](../../../docs/adr/0062-metrics-feature-and-counting-allocator.md)).
//!
//! Each thread counts into its own atomics, which are registered once and
//! summed by [`snapshot`], so that no hot path touches a shared counter.
//! Without the feature every function is empty.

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
}

#[cfg(feature = "metrics")]
mod on {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::sync::{Arc, Mutex};

    use super::Snapshot;

    #[derive(Default)]
    struct Local {
        packets_in: AtomicU64,
        bytes_in: AtomicU64,
        packets_out: AtomicU64,
        bytes_out: AtomicU64,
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

    pub fn read(bytes: usize) {
        let _ = LOCAL.try_with(|l| {
            l.bytes_in.fetch_add(bytes as u64, Relaxed);
        });
    }

    pub fn frame_in() {
        let _ = LOCAL.try_with(|l| {
            l.packets_in.fetch_add(1, Relaxed);
        });
    }

    pub fn frame_out() {
        let _ = LOCAL.try_with(|l| {
            l.packets_out.fetch_add(1, Relaxed);
        });
    }

    pub fn written(bytes: usize) {
        let _ = LOCAL.try_with(|l| {
            l.bytes_out.fetch_add(bytes as u64, Relaxed);
        });
    }

    /// The counters, summed over all threads.
    pub fn snapshot() -> Snapshot {
        let mut s = Snapshot::default();
        if let Ok(all) = ALL.lock() {
            for l in all.iter() {
                s.packets_in += l.packets_in.load(Relaxed);
                s.bytes_in += l.bytes_in.load(Relaxed);
                s.packets_out += l.packets_out.load(Relaxed);
                s.bytes_out += l.bytes_out.load(Relaxed);
            }
        }
        s
    }
}

#[cfg(feature = "metrics")]
pub(crate) use on::{frame_in, frame_out, read, written};

#[cfg(feature = "metrics")]
pub use on::snapshot;

#[cfg(not(feature = "metrics"))]
pub(crate) const fn read(_bytes: usize) {}
#[cfg(not(feature = "metrics"))]
pub(crate) const fn frame_in() {}
#[cfg(not(feature = "metrics"))]
pub(crate) const fn frame_out() {}
#[cfg(not(feature = "metrics"))]
pub(crate) const fn written(_bytes: usize) {}

/// The counters; all zero without the `metrics` feature.
#[cfg(not(feature = "metrics"))]
#[must_use]
pub const fn snapshot() -> Snapshot {
    Snapshot {
        packets_in: 0,
        bytes_in: 0,
        packets_out: 0,
        bytes_out: 0,
    }
}
