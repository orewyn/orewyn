//! The integration tests of `orewyn-anvil`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr,
    reason = "a test fails by panicking and prints for its reader, also in a shared helper"
)]

mod blending_storage;
mod entities;
mod entity_coverage;
mod formats;
mod helpers;
mod placed;
mod session_lock;
mod shared_save;
mod storage;
