//! Finds the item stacks, block entities and entities inside one another. It knows the
//! places of every `DataVersion` from 1.18 on, so that each step sees every stack.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt::{child, each};

use super::util::{ensure_namespaced, str_at};

/// What a visited compound is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Node {
    /// An item stack.
    Item,
    /// A block entity, on its own or in an item.
    BlockEntity,
    /// An entity, in a spawner, a beehive or an item.
    Entity,
}

/// Called for each node, the contents of a node before the node.
pub(crate) type Visit<'a> = dyn FnMut(Node, &mut NbtCompound) -> Result<(), FixError> + 'a;

/// The keys of an entity that hold a list of stacks.
const ENTITY_STACK_LISTS: &[&str] = &["ArmorItems", "HandItems", "Items", "Inventory"];
/// The keys of an entity that hold one stack. `Trident` is one only for some steps,
/// see [`super::apply`].
const ENTITY_STACKS: &[&str] = &[
    "Item",
    "item",
    "weapon",
    "FireworksItem",
    "SaddleItem",
    "ArmorItem",
    "DecorItem",
    "body_armor_item",
    "saddle",
];

/// Visits a block entity and everything in it.
pub(crate) fn block_entity(c: &mut NbtCompound, visit: &mut Visit<'_>) -> Result<(), FixError> {
    each(c, "Items", |s| item(s, visit))?;
    for key in ["item", "RecordItem", "Book"] {
        child(c, key, |s| item(s, visit))?;
    }
    child(c, "components", |m| components(m, visit))?;
    for key in ["Bees", "bees"] {
        each(c, key, |bee| bee_entity(bee, visit))?;
    }
    spawner(c, visit)?;
    for key in ["normal_config", "ominous_config"] {
        child(c, key, |config| spawner(config, visit))?;
    }
    vault(c, visit)?;
    visit(Node::BlockEntity, c)
}

fn spawner(c: &mut NbtCompound, visit: &mut Visit<'_>) -> Result<(), FixError> {
    for key in ["SpawnData", "spawn_data"] {
        child(c, key, |data| child(data, "entity", |e| entity(e, visit)))?;
    }
    for key in ["SpawnPotentials", "spawn_potentials"] {
        each(c, key, |entry| {
            child(entry, "data", |data| {
                child(data, "entity", |e| entity(e, visit))
            })
        })?;
    }
    Ok(())
}

fn vault(c: &mut NbtCompound, visit: &mut Visit<'_>) -> Result<(), FixError> {
    child(c, "config", |v| child(v, "key_item", |s| item(s, visit)))?;
    child(c, "server_data", |v| {
        each(v, "items_to_eject", |s| item(s, visit))
    })?;
    child(c, "shared_data", |v| {
        child(v, "display_item", |s| item(s, visit))
    })
}

fn bee_entity(bee: &mut NbtCompound, visit: &mut Visit<'_>) -> Result<(), FixError> {
    for key in ["EntityData", "entity_data"] {
        child(bee, key, |e| entity(e, visit))?;
    }
    Ok(())
}

/// Visits an item stack and everything in it. A compound without an `id` is no stack.
pub(crate) fn item(c: &mut NbtCompound, visit: &mut Visit<'_>) -> Result<(), FixError> {
    let Some(id) = str_at(c, "id").map(ensure_namespaced) else {
        return Ok(());
    };
    child(c, "tag", |tag| {
        for key in ["Items", "ChargedProjectiles"] {
            each(tag, key, |s| item(s, visit))?;
        }
        child(tag, "BlockEntityTag", |be| {
            item_block_entity(&id, be, visit)
        })?;
        child(tag, "EntityTag", |e| item_entity(&id, e, visit))
    })?;
    child(c, "components", |m| components(m, visit))?;
    visit(Node::Item, c)
}

/// A `BlockEntityTag` may lack its `id`; vanilla takes it from the item.
fn item_block_entity(
    item_id: &str,
    be: &mut NbtCompound,
    visit: &mut Visit<'_>,
) -> Result<(), FixError> {
    if be.get("id").is_none()
        && let Some(id) = block_entity_of(item_id)
    {
        be.insert("id", Nbt::String(id));
    }
    block_entity(be, visit)
}

/// An `EntityTag` may lack its `id`; vanilla takes it from some items.
fn item_entity(item_id: &str, e: &mut NbtCompound, visit: &mut Visit<'_>) -> Result<(), FixError> {
    if e.get("id").is_none()
        && let Some(id) = entity_of(item_id)
    {
        e.insert("id", Nbt::String(id));
    }
    entity(e, visit)
}

/// The entity type that the item places.
fn entity_of(item_id: &str) -> Option<String> {
    let name = item_id.strip_prefix("minecraft:")?;
    let kind = match name {
        "armor_stand" | "painting" | "item_frame" => name,
        "boat" => "oak_boat",
        _ if name.ends_with("minecart") => name,
        _ if name.ends_with("_boat") || name.ends_with("_raft") => name,
        _ => name.strip_suffix("_spawn_egg")?,
    };
    Some(format!("minecraft:{kind}"))
}

/// The block entity type of the block that the item places.
fn block_entity_of(item_id: &str) -> Option<String> {
    let name = item_id.strip_prefix("minecraft:")?;
    let kind = match name {
        "shield" => "banner",
        "spawner" | "mob_spawner" => "mob_spawner",
        "bee_nest" | "beehive" => "beehive",
        "trapped_chest" => "trapped_chest",
        "soul_campfire" => "campfire",
        "suspicious_sand" | "suspicious_gravel" => "brushable_block",
        _ if name.ends_with("shulker_box") => "shulker_box",
        _ if name.ends_with("_banner") => "banner",
        _ if name.ends_with("_hanging_sign") => "hanging_sign",
        _ if name.ends_with("_sign") => "sign",
        _ if name.ends_with("_bed") => "bed",
        _ if name.ends_with("_head") || name.ends_with("_skull") => "skull",
        _ => name,
    };
    Some(format!("minecraft:{kind}"))
}

/// Visits what the data components of an item or block entity hold.
fn components(c: &mut NbtCompound, visit: &mut Visit<'_>) -> Result<(), FixError> {
    each(c, "minecraft:container", |slot| {
        child(slot, "item", |s| item(s, visit))
    })?;
    for key in ["minecraft:bundle_contents", "minecraft:charged_projectiles"] {
        each(c, key, |s| item(s, visit))?;
    }
    each(c, "minecraft:bees", |bee| bee_entity(bee, visit))?;
    child(c, "minecraft:use_remainder", |s| item(s, visit))?;
    child(c, "minecraft:block_entity_data", |be| {
        block_entity(be, visit)
    })?;
    child(c, "minecraft:entity_data", |e| entity(e, visit))
}

/// Visits an entity, the stacks it holds and its passengers.
pub(crate) fn entity(c: &mut NbtCompound, visit: &mut Visit<'_>) -> Result<(), FixError> {
    for key in ENTITY_STACK_LISTS {
        each(c, key, |s| item(s, visit))?;
    }
    for key in ENTITY_STACKS {
        child(c, key, |s| item(s, visit))?;
    }
    child(c, "equipment", |slots| {
        let keys: Vec<String> = slots.iter().map(|(k, _)| k.to_owned()).collect();
        keys.iter()
            .try_for_each(|k| child(slots, k, |s| item(s, visit)))
    })?;
    child(c, "Offers", |offers| {
        each(offers, "Recipes", |trade| {
            for key in ["buy", "buyB", "sell"] {
                child(trade, key, |s| item(s, visit))?;
            }
            Ok(())
        })
    })?;
    for key in ["Particle", "custom_particle"] {
        child(c, key, |p| child(p, "item", |s| item(s, visit)))?;
    }
    // A falling block's block entity, and the spawner of a spawner minecart. Vanilla
    // leaves block entity data without an `id` as it is, the items in it too.
    child(c, "TileEntityData", |be| {
        if be.get("id").is_some() {
            block_entity(be, visit)
        } else {
            Ok(())
        }
    })?;
    spawner(c, visit)?;
    each(c, "Passengers", |e| entity(e, visit))?;
    visit(Node::Entity, c)
}
