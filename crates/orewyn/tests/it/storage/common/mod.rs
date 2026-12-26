//! What the block parity checks share.

#![allow(clippy::unwrap_used, reason = "test helpers")]

pub mod canonical;
pub mod layout;

pub use crate::common::recordings;
use orewyn::protocol::{Nbt, NbtCompound, NbtList};
