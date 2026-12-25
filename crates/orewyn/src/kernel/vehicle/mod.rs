//! What boats and minecarts share, as vanilla's `VehicleEntity` does: they live with their
//! chunks, wobble when hit and may carry a container.

pub(crate) mod cargo;
mod fleet;
mod wobble;

pub(crate) use fleet::{Fleet, Vehicle, block_of, chunk_at};
pub(crate) use wobble::{Blow, Wobble};
