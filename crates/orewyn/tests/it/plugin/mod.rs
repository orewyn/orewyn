//! The integration tests of `orewyn-plugin`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod commands;
mod common;
mod graph;
mod kinds;
mod manifest;
mod properties;
mod select;
