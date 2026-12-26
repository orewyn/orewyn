//! The integration tests of `orewyn-config`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod file;
mod parse_errors;
mod removed_keys;
mod secure_defaults;
mod templates;
mod world_keys;
