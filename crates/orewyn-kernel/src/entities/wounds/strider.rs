//! What the surroundings do to a strider and to no other mob: water and rain hurt it, lava
//! catches no fall on it and no flames show on it.
//!
//! `ponytail:` a thrown water bottle does not hurt it. Upgrade path: water sensitivity in the
//! potions.

use crate::kernel::combat::{Harm, Surroundings};
use crate::kernel::entities::Entity;

/// Whether lava holds the mob up.
pub(super) fn strides(e: &Entity) -> bool {
    e.living.as_ref().is_some_and(|b| b.strides)
}

/// What a tick in `at` does to a strider beyond the rules for players.
pub(super) fn weather(e: &mut Entity, at: &Surroundings, harms: &mut Vec<Harm>) {
    if !strides(e) {
        return;
    }
    if at.water || at.rain {
        harms.push(("drown", 1.0));
    }
}
