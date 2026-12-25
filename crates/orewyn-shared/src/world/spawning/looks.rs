//! How a mob that is new to a world looks.

use crate::world::prelude::*;
use crate::world::tag::Tag;

/// The looks of a new mob.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Looks {
    /// The keys of its appearance and their values, such as `variant` or `color`.
    pub keys: Vec<(&'static str, Tag)>,
    /// Whether it is a baby.
    pub baby: bool,
}

/// What the mobs of one group or herd have in common.
#[derive(Debug, Clone, Default)]
pub struct Group {
    /// The mobs that have joined it.
    pub members: u32,
    /// The variant or colour that the first of them chose for all.
    pub shared: Option<Tag>,
}
