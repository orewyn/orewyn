//! The entities of a structure: what a save takes of the box, and where a load puts them.
//!
//! `ponytail:` what is not saved with a chunk is not saved with a structure either: what
//! flies (arrows, thrown items) and lightning. Upgrade path: with their saved form.

mod collect;
mod discard;
mod place;
mod remove;
mod shape;

pub(crate) use shape::{placed_box, placed_size};
