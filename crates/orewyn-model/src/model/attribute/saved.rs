//! What plugins changed of the attributes of a player or a mob, as it is saved
//! ([ADR-2535](../../../../../docs/adr/ADR-2535-changed-attributes-are-saved.md)).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{ATTRIBUTES, AttributeKind};
use crate::model::{AttributeModifier, Modifiers};

/// One attribute that was changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedAttribute {
    /// Its name, without `minecraft:`.
    pub name: String,
    /// The base value that was set, if one was.
    pub base: Option<f64>,
    /// The modifiers that were added.
    pub modifiers: Vec<AttributeModifier>,
}

/// The attributes that have a base or a modifier, in the order of their names.
#[must_use]
pub fn saved_attributes(
    bases: &BTreeMap<&'static str, f64>,
    modifiers: &Modifiers,
) -> Vec<SavedAttribute> {
    let changed = ATTRIBUTES.iter().map(|a| SavedAttribute {
        name: a.name.to_owned(),
        base: bases.get(a.name).copied(),
        modifiers: modifiers.of(a.name).to_vec(),
    });
    changed
        .filter(|s| s.base.is_some() || !s.modifiers.is_empty())
        .collect()
}

/// The bases and modifiers of `saved`. What the game does not have and numbers that are
/// not finite are dropped, and a base is held within its range.
#[must_use]
pub fn loaded_attributes(saved: &[SavedAttribute]) -> (BTreeMap<&'static str, f64>, Modifiers) {
    let mut bases = BTreeMap::new();
    let mut modifiers = Modifiers::default();
    for one in saved {
        let Some(attribute) = AttributeKind::named(&one.name) else {
            continue;
        };
        if let Some(base) = one.base.filter(|b| b.is_finite()) {
            let (least, most) = attribute.range;
            bases.insert(attribute.name, base.clamp(least, most));
        }
        for modifier in one.modifiers.iter().filter(|m| m.amount.is_finite()) {
            modifiers.add(attribute.name, modifier.clone());
        }
    }
    (bases, modifiers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Operation;

    #[test]
    fn what_is_saved_loads_as_it_was() {
        let modifier = AttributeModifier {
            id: "test:more".to_owned(),
            amount: 0.5,
            operation: Operation::AddValue,
        };
        let mut modifiers = Modifiers::default();
        modifiers.add("armor", modifier);
        let bases = BTreeMap::from([("max_health", 30.0)]);
        let saved = saved_attributes(&bases, &modifiers);
        assert_eq!(loaded_attributes(&saved), (bases, modifiers));
    }

    #[test]
    fn what_no_game_has_is_dropped_and_a_base_is_held_in_its_range() {
        let saved = |name: &str, base| SavedAttribute {
            name: name.to_owned(),
            base: Some(base),
            modifiers: Vec::new(),
        };
        let all = [
            saved("wings", 1.0),
            saved("armor", f64::NAN),
            saved("minecraft:max_health", 5000.0),
        ];
        let (bases, _) = loaded_attributes(&all);
        assert_eq!(bases, BTreeMap::from([("max_health", 1024.0)]));
    }
}
