//! The vanilla combat rules. Expected numbers are worked out from the vanilla
//! formulas; the damage types and enchantment values come from `data/vanilla`
//! (`cargo xtask extract-data`).
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]
#![allow(
    clippy::float_cmp,
    reason = "results are exact, or compared by `close`"
)]

mod attacks;
mod food;
mod hits;
mod living;
mod nourishment;
mod recorded;
mod table;

use crate::combat_data::combat_data as data;
use orewyn_kernel::combat::{Living, Source, Traits};

fn source(kind: &str) -> Source {
    Source::environment(data().kind(kind).expect("damage type"))
}

#[track_caller]
fn close(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 1.0e-4, "{actual} != {expected}");
}

/// A player with 20 maximum health and this much left.
fn hurt(health: f32) -> Living {
    let mut living = Living::new(
        20.0,
        Traits {
            player: true,
            ..Traits::default()
        },
    );
    living.health = health;
    living
}

#[test]
fn unbreaking_spares_a_tool_vanillas_share_of_its_wear() {
    let values = &data().enchantments;
    let on = orewyn_kernel::combat::Enchantment::named("minecraft:unbreaking", 3).unwrap();
    assert!((values.spare_chance(on, false) - 0.75).abs() < 1e-6);
}

#[test]
fn impaling_adds_damage_only_against_what_is_sensitive_to_it() {
    let values = &data().enchantments;
    let on = orewyn_kernel::combat::Enchantment::named("minecraft:impaling", 2).unwrap();
    assert!((values.damage(on, false, false, true) - 5.0).abs() < 1e-6);
    assert!(values.damage(on, false, false, false).abs() < 1e-6);
}
