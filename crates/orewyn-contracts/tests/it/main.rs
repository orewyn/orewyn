//! The integration tests of `orewyn-contracts`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod commands;
mod common;
mod data;
mod engine_contracts;
mod graph;
mod manifest;
mod properties;
mod registry;
