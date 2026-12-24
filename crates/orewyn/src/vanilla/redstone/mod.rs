//! The parity redstone engine of `vanilla:redstone`: signal strength queries, dust, torches,
//! repeaters, comparators, inputs, receivers, pistons, note blocks, bells and copper bulbs, with vanilla's update order and tick timing.
//!
//! The engine owns no world. A [`Host`] gives it block states, the scheduled tick queue and the
//! neighbour updates, and calls the hooks of [`Redstone`] as vanilla calls the hooks of a block.
//! The engine is immutable, so a hook may re-enter it while another hook runs.

mod blocks;
mod contact;
mod diode;
mod dir;
mod engine;
mod host;
mod live;
mod piston;
mod rail;
mod removal;
pub mod signal;
mod state;
mod wire;

pub use dir::{Direction, offset};
pub use engine::Redstone;
pub use host::{Entities, Host, Noise, Support};
pub use live::{RedstoneLive, Shape};
pub use orewyn_shared::world::behaviour::{Flags, Moving, PushReaction, Pushing, TorchToggles};
pub use orewyn_shared::world::ticks::TickPriority;
pub use state::BlockId;
pub(crate) use state::Kind;
