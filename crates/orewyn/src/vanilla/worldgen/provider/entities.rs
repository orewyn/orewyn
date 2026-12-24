//! The entities of structures, from the generator's list to the chunk model.

use crate::storage::anvil::add_entities;
use crate::vanilla::worldgen::math::java;
use crate::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::{
    CartKind, Chunk, Compound, Frame, PlacedBody, SavedCart, SavedPlaced, Tag, hanging_middle,
    hanging_rotation,
};

use super::EncodeBlockEntity;
use crate::vanilla::worldgen::features::{ChunkData, StructureEntity, TemplateMob};

/// Writes the entities that structures placed into `chunk`: each chest minecart where vanilla
/// spawns it, at the middle of the block of its rail, and each item frame hung in its block.
pub(super) fn write(chunk: &mut Chunk, data: &ChunkData, encode: EncodeBlockEntity) {
    let (mut carts, mut frames) = (Vec::new(), Vec::new());
    for entity in data.entities() {
        match *entity {
            StructureEntity::ChestCart {
                at,
                loot_table,
                seed,
            } => carts.push(chest_cart(at, loot_table, seed, encode)),
            StructureEntity::ItemFrame {
                block,
                facing,
                item,
            } => frames.push(item_frame(block, facing, item, encode)),
            // Written by `write_mobs`, into what the chunk model keeps unread.
            StructureEntity::Mob(_) => {}
        }
    }
    chunk.minecarts = (!carts.is_empty()).then_some(carts);
    if !frames.is_empty() {
        chunk.placed.get_or_insert_default().extend(frames);
    }
}

/// Writes the mobs of templates into the entity list of `chunk`, which the model keeps unread
/// and storage saves where vanilla reads it. The spawning of the world reads it too.
pub(super) fn write_mobs(chunk: &mut Chunk, data: &ChunkData) -> Result<(), String> {
    let mobs: Vec<_> = data
        .entities()
        .iter()
        .filter_map(|entity| match entity {
            StructureEntity::Mob(mob) => Some(mob_nbt(mob)),
            _ => None,
        })
        .collect();
    add_entities(&mut chunk.opaque, mobs).map_err(|e| e.to_string())
}

fn mob_nbt(mob: &TemplateMob) -> NbtCompound {
    let list = |items| Nbt::List(NbtList::new(items).unwrap_or_default());
    // The block of the mob fixes its UUID, as it does that of a hung entity.
    let block = mob.position.map(|c| java::d2i(c.floor()));
    let uuid = hung_uuid(block, 0);
    let ints = uuid
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| i32::from_be_bytes(*b));
    NbtCompound::new()
        .with("id", Nbt::String(mob.kind.to_string()))
        .with("Pos", list(mob.position.map(Nbt::Double).to_vec()))
        .with("Rotation", list([mob.yaw, 0.0].map(Nbt::Float).to_vec()))
        .with("UUID", Nbt::IntArray(ints.collect()))
}

fn chest_cart(at: [i32; 3], loot_table: &str, seed: i64, encode: EncodeBlockEntity) -> SavedCart {
    let loot = Compound::from([
        ("LootTable".into(), Tag::String(loot_table.into())),
        ("LootTableSeed".into(), Tag::Long(seed)),
    ]);
    SavedCart {
        kind: CartKind::Chest,
        position: at.map(|v| f64::from(v) + 0.5),
        motion: [0.0; 3],
        rotation: [0.0; 2],
        flipped: false,
        nbt: encode(&loot),
    }
}

fn item_frame(block: [i32; 3], facing: u8, item: &str, encode: EncodeBlockEntity) -> SavedPlaced {
    let stack = Compound::from([
        ("id".into(), Tag::String(item.into())),
        ("count".into(), Tag::Int(1)),
    ]);
    SavedPlaced {
        uuid: hung_uuid(block, facing),
        position: hanging_middle(block, facing, [1, 1]),
        rotation: hanging_rotation(facing),
        body: PlacedBody::Frame(Frame {
            block,
            facing,
            item: encode(&stack),
            ..Frame::default()
        }),
        nbt: Vec::new(),
    }
}

/// A UUID of version 4 form that the place of a hung entity fixes, so that a chunk that is
/// generated again holds the same entity and nothing draws from the structure's random.
fn hung_uuid([x, y, z]: [i32; 3], facing: u8) -> [u8; 16] {
    let mut out = [0; 16];
    let parts = [x, y, z, i32::from(facing)];
    for (to, part) in out.as_chunks_mut::<4>().0.iter_mut().zip(parts) {
        *to = part.to_be_bytes();
    }
    out[6] = 0x40;
    out[8] = 0x80;
    out
}
