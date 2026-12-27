//! The integration tests of `orewyn-config`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

mod file;
mod parse_errors;
mod removed_keys;
mod templates;
mod world_keys;
