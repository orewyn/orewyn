//! An in-memory [`Host`] that follows vanilla's block writes, neighbour updates and scheduled
//! ticks. It knows nothing about redstone: every decision about a block is the engine's.

#![allow(
    dead_code,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code; each test target and the bench use a part of this module"
)]

mod facts;
mod host;
mod pistons;
mod store;
mod updater;
mod world;

pub use facts::{Fact, Facts};
pub use world::{World, registry};
