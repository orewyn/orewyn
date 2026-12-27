//! The integration tests of `orewyn-host`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod database_files;
mod database_limits;
mod database_messages;
mod database_tls;
mod databases;
mod engine;
mod vibrations;
