//! The `attack_range` component, for the reach of an attack, and the
//! `attribute_modifiers` component.

use crate::model::item::{AttackRange, ItemModifier, ItemReach};
use crate::model::{AttributeModifier, Operation};
use crate::wire::{Nbt, NbtCompound};

use super::decode;

const MODIFIERS: &str = "minecraft:attribute_modifiers";

pub(super) fn item_reach(components: &[u8]) -> ItemReach {
    let components = decode(components);
    let range = components.get("minecraft:attack_range");
    ItemReach {
        attack_range: range.and_then(Nbt::as_compound).map(attack_range),
    }
}

/// The modifiers that a component patch sets; a patch that takes the component away sets
/// none.
pub(super) fn attribute_modifiers(components: &[u8]) -> Option<Vec<ItemModifier>> {
    let components = decode(components);
    if components.get(&format!("!{MODIFIERS}")).is_some() {
        return Some(Vec::new());
    }
    let list = match components.get(MODIFIERS)? {
        Nbt::List(list) => list.items(),
        _ => &[],
    };
    Some(list.iter().filter_map(modifier).collect())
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

/// One entry of the component.
fn modifier(entry: &Nbt) -> Option<ItemModifier> {
    let entry = entry.as_compound()?;
    let text = |key: &str| entry.get(key).and_then(Nbt::as_str);
    let short = |id: &str| id.strip_prefix("minecraft:").unwrap_or(id).to_owned();
    let operation = match text("operation")? {
        "add_value" => Operation::AddValue,
        "add_multiplied_base" => Operation::AddMultipliedBase,
        "add_multiplied_total" => Operation::AddMultipliedTotal,
        _ => return None,
    };
    let modifier = AttributeModifier {
        id: short(text("id")?),
        amount: number(entry.get("amount"))?,
        operation,
    };
    Some(ItemModifier {
        attribute: short(text("type")?),
        slot: text("slot").unwrap_or("any").to_owned(),
        modifier,
    })
}

fn number(tag: Option<&Nbt>) -> Option<f64> {
    match tag? {
        Nbt::Float(value) => Some(f64::from(*value)),
        Nbt::Double(value) => Some(*value),
        _ => None,
    }
}
