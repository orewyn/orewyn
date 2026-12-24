//! The integration tests of `orewyn-host`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod databases;
mod engine;
mod pause_links;
mod resource_packs;
