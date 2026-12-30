//! The byte form of [`MobType`].

use super::MobHealth;
use crate::world::db::records;

use super::{MobType, Monster};

records! {
    Monster { follow_range, armor, experience, undead, burns, alerts }
    MobHealth { wild, tamed }
    MobType {
        kind, eats, health, bite, monster, leashes, swells, forages, rules, wants, clicks, mount
    }
}
