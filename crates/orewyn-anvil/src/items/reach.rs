//! The `attack_range` and `attribute_modifiers` components, for the reach of an attack.

use crate::model::item::{AttackRange, ItemReach};
use crate::model::{AttributeModifier, Operation};
use crate::wire::{Nbt, NbtCompound};

use super::decode;

const ATTRIBUTE: &str = "minecraft:entity_interaction_range";

pub(super) fn item_reach(components: &[u8]) -> ItemReach {
    let components = decode(components);
    let range = components.get("minecraft:attack_range");
    let modifiers = components.get("minecraft:attribute_modifiers");
    let modifiers = match modifiers {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    };
    ItemReach {
        attack_range: range.and_then(Nbt::as_compound).map(attack_range),
        modifiers: modifiers.iter().filter_map(modifier).collect(),
    }
}

/// A key that the component leaves out has vanilla's default.
fn attack_range(range: &NbtCompound) -> AttackRange {
    let read = |key: &str, default: f64| number(range.get(key)).unwrap_or(default);
    AttackRange {
        survival: (read("min_reach", 0.0), read("max_reach", 3.0)),
        creative: (
            read("min_creative_reach", 0.0),
            read("max_creative_reach", 5.0),
        ),
        margin: read("hitbox_margin", f64::from(0.3_f32)),
    }
}

/// An entry that changes the interaction range, with its slot group.
fn modifier(entry: &Nbt) -> Option<(String, AttributeModifier)> {
    let entry = entry.as_compound()?;
    let text = |key: &str| entry.get(key).and_then(Nbt::as_str);
    if text("type")? != ATTRIBUTE {
        return None;
    }
    let operation = match text("operation")? {
        "add_value" => Operation::AddValue,
        "add_multiplied_base" => Operation::AddMultipliedBase,
        "add_multiplied_total" => Operation::AddMultipliedTotal,
        _ => return None,
    };
    let modifier = AttributeModifier {
        id: text("id")?.to_owned(),
        amount: number(entry.get("amount"))?,
        operation,
    };
    Some((text("slot").unwrap_or("any").to_owned(), modifier))
}

fn number(tag: Option<&Nbt>) -> Option<f64> {
    match tag? {
        Nbt::Float(value) => Some(f64::from(*value)),
        Nbt::Double(value) => Some(*value),
        _ => None,
    }
}
