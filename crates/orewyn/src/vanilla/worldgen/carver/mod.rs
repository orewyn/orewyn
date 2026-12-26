//! Carvers: caves and canyons, as 26.4.1 runs them.
//!
//! A carver writes into a [`CarvingMask`] before the terrain is filled; the fill step
//! reads the mask and lets the aquifer decide what a carved block becomes. The mask
//! for one chunk comes from the carvers of the 17 by 17 chunks around it.

mod providers;

pub use providers::VerticalAnchor;
