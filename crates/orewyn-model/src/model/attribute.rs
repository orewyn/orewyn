//! Vanilla's attributes: what each is for a player and for any other living entity, and how
//! its modifiers add up
//! ([ADR-2534](../../../../docs/adr/ADR-2534-plugins-read-the-full-value-of-every-attribute.md)).

use std::collections::BTreeMap;

use super::{AttributeModifier, Modifiers};

mod saved;
pub use saved::{SavedAttribute, loaded_attributes, saved_attributes};

/// An entry of vanilla's `attribute` registry.
#[derive(Debug, Clone, Copy)]
pub struct AttributeKind {
    /// Its name, without `minecraft:`.
    pub name: &'static str,
    /// The base value of a player.
    pub base: f64,
    /// The base value of a living entity that has none of its own.
    pub default: f64,
    /// The least and most that vanilla allows.
    pub range: (f64, f64),
    /// Whether vanilla tells clients of it.
    pub synced: bool,
}

/// An attribute that clients are told of.
const fn synced(name: &'static str, base: (f64, f64), range: (f64, f64)) -> AttributeKind {
    AttributeKind {
        name,
        base: base.0,
        default: base.1,
        range,
        synced: true,
    }
}

/// An attribute that only the server uses.
const fn local(name: &'static str, base: (f64, f64), range: (f64, f64)) -> AttributeKind {
    AttributeKind {
        synced: false,
        ..synced(name, base, range)
    }
}

/// Every attribute of the game, in the order of their names.
pub const ATTRIBUTES: [AttributeKind; 40] = [
    synced("air_drag_modifier", (1.0, 1.0), (0.0, 2048.0)),
    synced("armor", (0.0, 0.0), (0.0, 30.0)),
    synced("armor_toughness", (0.0, 0.0), (0.0, 20.0)),
    local("attack_damage", (1.0, 2.0), (0.0, 2048.0)),
    local("attack_knockback", (0.0, 0.0), (0.0, 5.0)),
    synced("attack_speed", (4.0, 4.0), (0.0, 1024.0)),
    synced("below_name_distance", (10.0, 10.0), (0.0, 512.0)),
    synced("block_break_speed", (1.0, 1.0), (0.0, 1024.0)),
    synced("block_interaction_range", (4.5, 4.5), (0.0, 64.0)),
    synced("bounciness", (0.0, 0.0), (0.0, 1.0)),
    synced("burning_time", (1.0, 1.0), (0.0, 1024.0)),
    synced("camera_distance", (4.0, 4.0), (0.0, 32.0)),
    synced("explosion_knockback_resistance", (0.0, 0.0), (0.0, 1.0)),
    synced("entity_interaction_range", (3.0, 3.0), (0.0, 64.0)),
    synced("fall_damage_multiplier", (1.0, 1.0), (0.0, 100.0)),
    synced("flying_speed", (0.4, 0.4), (0.0, 1024.0)),
    local("follow_range", (32.0, 32.0), (0.0, 2048.0)),
    synced("friction_modifier", (1.0, 1.0), (0.0, 2048.0)),
    synced("gravity", (0.08, 0.08), (-1.0, 1.0)),
    synced(
        "jump_strength",
        (0.42_f32 as f64, 0.42_f32 as f64),
        (0.0, 32.0),
    ),
    local("knockback_resistance", (0.0, 0.0), (-2.0, 1.0)),
    synced("luck", (0.0, 0.0), (-1024.0, 1024.0)),
    synced("max_absorption", (0.0, 0.0), (0.0, 2048.0)),
    synced("max_health", (20.0, 20.0), (1.0, 1024.0)),
    synced("mining_efficiency", (0.0, 0.0), (0.0, 1024.0)),
    synced("movement_efficiency", (0.0, 0.0), (0.0, 1.0)),
    synced("movement_speed", (0.1_f32 as f64, 0.7), (0.0, 1024.0)),
    synced("name_tag_distance", (64.0, 64.0), (0.0, 512.0)),
    synced("oxygen_bonus", (0.0, 0.0), (0.0, 1024.0)),
    synced("safe_fall_distance", (3.0, 3.0), (-1024.0, 1024.0)),
    synced("scale", (1.0, 1.0), (0.0625, 16.0)),
    synced("sneaking_speed", (0.3, 0.3), (0.0, 1.0)),
    local("spawn_reinforcements", (0.0, 0.0), (0.0, 1.0)),
    synced("step_height", (0.6, 0.6), (0.0, 10.0)),
    synced("submerged_mining_speed", (0.2, 0.2), (0.0, 20.0)),
    synced("sweeping_damage_ratio", (0.0, 0.0), (0.0, 1.0)),
    local("tempt_range", (10.0, 10.0), (0.0, 2048.0)),
    synced("water_movement_efficiency", (0.0, 0.0), (0.0, 1.0)),
    local(
        "waypoint_receive_range",
        (60_000_000.0, 0.0),
        (0.0, 60_000_000.0),
    ),
    local(
        "waypoint_transmit_range",
        (60_000_000.0, 0.0),
        (0.0, 60_000_000.0),
    ),
];

impl AttributeKind {
    /// The attribute with this name, with or without `minecraft:`.
    #[must_use]
    pub fn named(name: &str) -> Option<&'static Self> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        ATTRIBUTES.iter().find(|a| a.name == name)
    }

    /// `base` with `modifiers`, held within the range.
    #[must_use]
    pub fn total(&self, base: f64, modifiers: &[AttributeModifier]) -> f64 {
        let (least, most) = self.range;
        super::status_effect::total(base, modifiers).clamp(least, most)
    }
}

/// The attributes of one player or mob, as plugins read them.
#[derive(Debug, Clone, PartialEq)]
pub struct AttributesRead {
    /// The base values that are known, in the order of [`ATTRIBUTES`].
    bases: [Option<f64>; ATTRIBUTES.len()],
    /// The modifiers that plugins added.
    pub modifiers: Modifiers,
    /// What items, enchantments, effects and the body add, by attribute.
    pub worn: Vec<(&'static str, AttributeModifier)>,
}

impl AttributesRead {
    /// With the base value that `base` knows of each attribute.
    pub fn new(modifiers: Modifiers, mut base: impl FnMut(&AttributeKind) -> Option<f64>) -> Self {
        let bases = std::array::from_fn(|i| ATTRIBUTES.get(i).and_then(&mut base));
        Self {
            bases,
            modifiers,
            worn: Vec::new(),
        }
    }

    /// The base value of `attribute`, if it is known.
    #[must_use]
    pub fn base(&self, attribute: &AttributeKind) -> Option<f64> {
        let mut all = ATTRIBUTES.iter().zip(self.bases);
        all.find(|(a, _)| a.name == attribute.name)?.1
    }

    /// The value of `attribute` with everything on it, if its base is known. As in vanilla,
    /// an attribute has one modifier of each ID, and a later one replaces an earlier one.
    #[must_use]
    pub fn value(&self, attribute: &AttributeKind) -> Option<f64> {
        let worn = self.worn.iter().filter(|w| w.0 == attribute.name);
        let added = self.modifiers.of(attribute.name);
        let by_id: BTreeMap<&str, &AttributeModifier> = worn
            .map(|w| &w.1)
            .chain(added)
            .map(|m| (m.id.as_str(), m))
            .collect();
        let all: Vec<AttributeModifier> = by_id.into_values().cloned().collect();
        Some(attribute.total(self.base(attribute)?, &all))
    }
}
