//! What boats and minecarts share, as vanilla does: they live with their chunks, wobble when hit
//! and may carry a container.

pub(crate) mod cargo;
mod contact;
mod crew;
mod fleet;
mod harm;
mod name;
mod target;
mod wobble;

pub(crate) use contact::hazards;
pub(crate) use crew::Crew;
pub(crate) use fleet::{Fleet, Vehicle, block_of, chunk_at};
pub(crate) use harm::Harm;
pub(crate) use name::ShownName;
pub(crate) use wobble::{Blow, Wobble};
