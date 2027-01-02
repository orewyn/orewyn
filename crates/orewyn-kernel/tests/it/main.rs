//! The integration tests of `orewyn-kernel`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking, also in a shared helper"
)]

mod backups;
mod bands;
mod batching;
mod chain;
mod columns;
mod combat;
#[path = "common/combat_data.rs"]
mod combat_data;
mod common;
mod critical;
mod decisions;
mod determinism;
mod event_cost;
#[path = "common/fixtures.rs"]
mod fixtures;
mod forged_events;
mod grid;
mod hostile;
mod intake;
mod late;
mod log_text;
mod login;
#[path = "../../../orewyn/tests/it/common/logs.rs"]
mod logs;
mod machine;
mod merge;
mod merge_common;
mod merge_examples;
mod native;
mod path_common;
mod path_move;
mod path_service;
mod path_walk;
mod periodic_saves;
mod replay;
mod tick_event;
mod tracking;
mod tracking_common;
mod tracking_scale;
mod tracking_sync;
mod worlds;
