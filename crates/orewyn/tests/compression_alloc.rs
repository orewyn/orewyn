//! A compressed frame reuses the compressor: its state is some 300 KiB, and
//! making one for each packet gave `core:worlds` a jump in allocated bytes
//! once the join packet passed the compression threshold.
//!
//! One test only: the counting allocator counts every thread.

use std::alloc::System;

use orewyn::net::frame;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

#[test]
fn a_compressed_frame_reuses_a_compressor() {
    let payload = vec![7_u8; 1024];
    let first = frame::encode(&payload, Some(256));
    let region = Region::new(ALLOC);
    let second = frame::encode(&payload, Some(256));
    let other = std::thread::scope(|s| s.spawn(|| frame::encode(&payload, Some(256))).join());
    let bytes = region.change().bytes_allocated;
    assert_eq!(first, second);
    assert_eq!(first, other.unwrap());
    assert!(bytes < 32 * 1024, "{bytes} bytes for two 1 KiB packets");
}
