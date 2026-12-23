//! Neutral item stacks as packets have them, and back from a creative client.
//!
//! `ponytail:` the damage, the names, the lore and `unbreakable` go to clients; every other
//! component is kept by the instance and not shown. Upgrade path: a codec from NBT for each
//! component, with the enchantments of 0.5.0 first.

use orewyn_model::CreativeItem;
use orewyn_model::item::ItemStack;
use orewyn_protocol::generated::types::ItemStack as Wire;
use orewyn_protocol::generated::types::{ComponentPatch, DataComponent, UntrustedItemStack};
use orewyn_protocol::{
    Encode, Nbt, NbtCompound, NbtList, Patch, PrefixedVec, TextComponent, VarInt,
};

const CUSTOM_NAME: &str = "minecraft:custom_name";
const ITEM_NAME: &str = "minecraft:item_name";
const LORE: &str = "minecraft:lore";
const UNBREAKABLE: &str = "minecraft:unbreakable";

fn text(nbt: &Nbt) -> Option<TextComponent> {
    TextComponent::from_nbt(nbt.clone()).ok()
}

/// The components of the stored NBT that clients are told about.
fn shown(components: &[u8]) -> Vec<DataComponent> {
    let mut input = components;
    let Ok(stored) = NbtCompound::decode_stored(&mut input) else {
        return Vec::new();
    };
    stored
        .iter()
        .filter_map(|(key, value)| match key {
            CUSTOM_NAME => Some(DataComponent::CustomName {
                value: text(value)?,
            }),
            ITEM_NAME => Some(DataComponent::ItemName {
                value: text(value)?,
            }),
            LORE => {
                let Nbt::List(lines) = value else {
                    return None;
                };
                let lines = lines.items().iter().filter_map(text).collect();
                Some(DataComponent::Lore {
                    value: PrefixedVec::new(lines).ok()?,
                })
            }
            UNBREAKABLE => Some(DataComponent::Unbreakable),
            _ => None,
        })
        .collect()
}

pub(crate) fn wire(stack: Option<&ItemStack>) -> Wire {
    let Some(stack) = stack else {
        return Wire::Empty;
    };
    let mut added = shown(&stack.components);
    if stack.damage > 0 {
        added.push(DataComponent::Damage {
            value: VarInt(i32::try_from(stack.damage).unwrap_or(i32::MAX)),
        });
    }
    Wire::Stack {
        count: VarInt(stack.count.into()),
        item: VarInt(stack.kind.id),
        components: ComponentPatch {
            changes: Patch {
                added,
                removed: Vec::new(),
            },
        },
    }
}

/// What a creative client put in a slot; `None` empties it.
pub(crate) fn creative(stack: &UntrustedItemStack) -> Option<CreativeItem> {
    let UntrustedItemStack::Stack {
        count,
        item,
        components,
    } = stack
    else {
        return None;
    };
    let mut damage = 0;
    let mut kept = NbtCompound::new();
    for component in &components.changes.added {
        match &component.0 {
            DataComponent::Damage { value } => damage = u32::try_from(value.0).unwrap_or(0),
            DataComponent::CustomName { value } => {
                kept.insert(CUSTOM_NAME, value.as_nbt().clone());
            }
            DataComponent::ItemName { value } => {
                kept.insert(ITEM_NAME, value.as_nbt().clone());
            }
            DataComponent::Lore { value } => {
                let lines = value.iter().map(|t| t.as_nbt().clone()).collect();
                if let Ok(lines) = NbtList::new(lines) {
                    kept.insert(LORE, Nbt::List(lines));
                }
            }
            DataComponent::Unbreakable => {
                kept.insert(UNBREAKABLE, Nbt::Compound(NbtCompound::new()));
            }
            _ => {}
        }
    }
    let mut bytes = Vec::new();
    if kept.iter().next().is_some() {
        kept.encode(&mut bytes);
    }
    Some(CreativeItem {
        item: item.0,
        count: count.0,
        damage,
        components: bytes,
    })
}
