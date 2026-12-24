//! The integration tests of `orewyn-world`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod chunk;
mod db_round_trip;
mod guest_build;
mod palette;
mod registry;
