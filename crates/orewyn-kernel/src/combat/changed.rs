//! What plugins changed of the attributes that a hit reads
//! ([ADR-2709](../../../../docs/adr/ADR-2709-combat-reads-the-attributes-that-plugins-set.md)).

use std::collections::BTreeMap;

use super::Equipment;
use crate::model::{AttributeKind, AttributeModifier, Modifiers};

/// The base values and modifiers that plugins put on one player or mob.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Changed<'a> {
    pub bases: &'a BTreeMap<&'static str, f64>,
    pub modifiers: &'a Modifiers,
}

impl<'a> Changed<'a> {
    /// The base of `name` that a plugin set, else `own`.
    pub(crate) fn base(self, name: &str, own: f64) -> f64 {
        self.bases.get(name).copied().unwrap_or(own)
    }

    pub(crate) fn modifiers(self, name: &str) -> &'a [AttributeModifier] {
        self.modifiers.of(name)
    }

    /// The value of `name` for one whose own base is `own`, with what `worn` adds. Where
    /// no plugin changed it, that is their sum.
    pub(crate) fn value(self, name: &str, own: f64, worn: f64) -> f64 {
        let added = self.modifiers(name);
        let set = self.bases.contains_key(name);
        match AttributeKind::named(name) {
            Some(a) if set || !added.is_empty() => a.total(self.base(name, own) + worn, added),
            _ => own + worn,
        }
    }

    /// `value` with the modifiers that plugins added to `name`, within its range.
    pub(crate) fn modified(self, name: &str, value: f64) -> f64 {
        let added = self.modifiers(name);
        AttributeKind::named(name).map_or(value, |a| a.total(value, added))
    }

    /// Makes the sums of the worn armour the values of the attributes, for one whose own
    /// armour is `armor`.
    pub(crate) fn protect(self, worn: &mut Equipment, armor: f64) {
        worn.armor = self.value("armor", armor, worn.armor);
        worn.toughness = self.value("armor_toughness", 0.0, worn.toughness);
        let resistance = worn.knockback_resistance;
        worn.knockback_resistance = self.value("knockback_resistance", 0.0, resistance);
    }
}
