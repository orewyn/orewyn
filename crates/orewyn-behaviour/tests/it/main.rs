//! The integration tests of `orewyn-behaviour`, one module for each of its modules.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr,
    reason = "a test fails by panicking and prints for its reader, also in a shared helper"
)]

mod light;
mod loot;
mod progress;
mod rules;
