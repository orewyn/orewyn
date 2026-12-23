//! `ShipwreckPiece` and `OceanRuinPiece`: the template pieces of the sea, which find their
//! height when their chunk is decorated.

mod ruin;
mod shipwreck;
mod spot;

pub(crate) use ruin::{Ruin, Warmth};
pub(crate) use shipwreck::Shipwreck;
pub(crate) use spot::TemplateSpot;
