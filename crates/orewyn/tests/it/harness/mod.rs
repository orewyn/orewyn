//! The integration tests of `orewyn-sdk-test`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod common;
mod faults;
mod harness;
mod images;
mod structures;
mod timing;
