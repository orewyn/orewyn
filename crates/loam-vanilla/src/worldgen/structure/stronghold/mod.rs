//! `StrongholdStructure` and `StrongholdPieces`: the rooms grown from a spiral stair, tried
//! again with another seed until one of them is a portal room, and their blocks.

mod crossing;
mod door;
mod layout;
mod library;
mod piece;
mod portal;
mod rooms;
mod weights;

pub(super) use layout::layout;

#[cfg(test)]
mod tests;
