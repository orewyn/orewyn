//! The integration tests of `orewyn-link`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking, also in a shared helper"
)]

mod certificates;
mod common;
mod identity;
mod limits;
mod places;
mod versions;
