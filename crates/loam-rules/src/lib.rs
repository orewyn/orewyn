//! The vanilla rules that hold for a whole world: game rules, the weather cycle,
//! sleeping and the world border.
//!
//! Every type is plain state and pure decisions. Nothing here reads a chunk,
//! sends a packet, touches a file or starts a thread: the caller passes the few
//! values a decision needs and applies what comes back, and `loam-anvil` saves
//! the state. Nothing allocates, so all of it can run each tick.
//!
//! Randomness comes from a [`loam_vanilla_gen::random::RandomSource`] that the
//! caller seeds, so a run can be repeated.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod border;
pub mod game_rules;
mod pos;
pub mod sleep;
pub mod weather;

pub use pos::BlockPos;
