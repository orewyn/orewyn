//! The byte form of [`MobType`].

use crate::world::db::records;

use super::{MobType, Monster};

records! {
    Monster { follow_range, armor, experience, undead, burns, alerts }
    MobType {
        kind, eats, health, bite, monster, leashes, swells, forages, rules, wants, clicks, mount
    }
}
