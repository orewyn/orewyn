//! The database of the plugins, as its caller sees it.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod database_files;
mod database_limits;
mod database_messages;
mod database_tls;
mod databases;

#[path = "../../../orewyn/tests/it/common/logs.rs"]
mod logs;
