//! The integration tests of `loam-net`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod auth_exchange;
mod auth_session;
mod connection;
mod frame;
