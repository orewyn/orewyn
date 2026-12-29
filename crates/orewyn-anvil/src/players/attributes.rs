//! The `attributes` list of a player, as vanilla writes it.

use crate::model::{AttributeKind, AttributeModifier, Operation, SavedAttribute};
use crate::wire::{Nbt, NbtCompound};

use crate::tag::list;

/// The operations by the names that vanilla saves.
const OPERATIONS: [(&str, Operation); 3] = [
    ("add_value", Operation::AddValue),
    ("add_multiplied_base", Operation::AddMultipliedBase),
    ("add_multiplied_total", Operation::AddMultipliedTotal),
];

/// What vanilla saves of an effect's modifier, which the saved effect gives again.
const OF_AN_EFFECT: &str = "effect.";

fn short(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

fn compounds(nbt: Option<&Nbt>) -> impl Iterator<Item = &NbtCompound> {
    let items = match nbt {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    };
    items.iter().filter_map(Nbt::as_compound)
}

fn number(c: &NbtCompound, key: &str) -> Option<f64> {
    match c.get(key) {
        Some(&Nbt::Double(v)) if v.is_finite() => Some(v),
        _ => None,
    }
}

fn read_modifier(c: &NbtCompound) -> Option<AttributeModifier> {
    let id = short(c.get("id")?.as_str()?);
    let named = c.get("operation")?.as_str()?;
    let operation = OPERATIONS.iter().find(|o| o.0 == named)?.1;
    (!id.starts_with(OF_AN_EFFECT)).then_some(AttributeModifier {
        id: id.to_owned(),
        amount: number(c, "amount")?,
        operation,
    })
}

pub(super) fn read(root: &NbtCompound) -> Vec<SavedAttribute> {
    let entries = compounds(root.get("attributes"));
    entries
        .filter_map(|c| {
            Some(SavedAttribute {
                name: short(c.get("id")?.as_str()?).to_owned(),
                base: number(c, "base"),
                modifiers: compounds(c.get("modifiers"))
                    .filter_map(read_modifier)
                    .collect(),
            })
        })
        .collect()
}

fn id(name: &str) -> Nbt {
    let namespace = if name.contains(':') { "" } else { "minecraft:" };
    Nbt::String(format!("{namespace}{name}"))
}

fn write_modifier(m: &AttributeModifier) -> Nbt {
    let operation = OPERATIONS.iter().find(|o| o.1 == m.operation);
    let operation = operation.map_or("add_value", |o| o.0);
    Nbt::Compound(
        NbtCompound::new()
            .with("id", id(&m.id))
            .with("amount", Nbt::Double(m.amount))
            .with("operation", Nbt::String(operation.to_owned())),
    )
}

pub(super) fn write(root: &mut NbtCompound, attributes: &[SavedAttribute]) {
    root.remove("attributes");
    let entries: Vec<Nbt> = attributes
        .iter()
        .filter_map(|a| {
            // Vanilla reads a missing base as 0, so the player's own goes in.
            let own = AttributeKind::named(&a.name)?.base;
            let mut entry = NbtCompound::new()
                .with("id", id(&a.name))
                .with("base", Nbt::Double(a.base.unwrap_or(own)));
            if !a.modifiers.is_empty() {
                let modifiers = a.modifiers.iter().map(write_modifier).collect();
                entry.insert("modifiers", list(modifiers));
            }
            Some(Nbt::Compound(entry))
        })
        .collect();
    if !entries.is_empty() {
        root.insert("attributes", list(entries));
    }
}
