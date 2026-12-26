//! The integration tests of `orewyn-kernel`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking, also in a shared helper"
)]

mod bands;
mod batching;
mod chain;
mod circuit_regions;
mod columns;
mod combat;
mod common;
mod decisions;
mod determinism;
mod event_cost;
#[path = "common/fixtures.rs"]
mod fixtures;
mod grid;
mod hostile;
mod intake;
mod login;
mod machine;
mod merge;
mod merge_common;
mod merge_examples;
mod native;
mod partition;
mod path_common;
mod path_move;
mod path_service;
mod path_vanilla;
mod path_walk;
mod rays_vanilla;
mod region_map;
mod regions;
mod replay;
mod rescope;
mod route;
mod tracking;
mod tracking_common;
mod tracking_scale;
mod tracking_sync;
mod worlds;
