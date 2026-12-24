//! The entities of structures, from the generator's list to the chunk model.

use crate::storage::anvil::add_entities;
use crate::vanilla::worldgen::math::java;
use crate::wire::NbtCompound;
use orewyn_shared::world::{
    CartKind, Chunk, Compound, Frame, PlacedBody, SavedCart, SavedPlaced, Tag, hanging_middle,
    hanging_rotation,
};

use super::{EncodeBlockEntity, ReadPlacedEntity};
use crate::vanilla::worldgen::features::{ChunkData, StructureEntity};

/// Writes the entities that structures placed into `chunk`: each chest minecart where vanilla
/// spawns it, at the middle of the block of its rail, each item frame hung in its block, and
/// each armour stand of a template. Without `read`, the stands are left out.
pub(super) fn write(
    chunk: &mut Chunk,
    data: &ChunkData,
    encode: EncodeBlockEntity,
    read: Option<ReadPlacedEntity>,
) {
    let (mut carts, mut placed) = (Vec::new(), Vec::new());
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
            } => placed.push(item_frame(block, facing, item, encode)),
            StructureEntity::ArmorStand { block, ref nbt } => {
                placed.extend(read.and_then(|read| armor_stand(block, nbt, encode, read)));
            }
            // Written by `write_mobs`, into what the chunk model keeps unread.
            StructureEntity::Mob { .. } => {}
        }
    }
    chunk.minecarts = (!carts.is_empty()).then_some(carts);
    if !placed.is_empty() {
        chunk.placed.get_or_insert_default().extend(placed);
    }
}

/// Writes the mobs of templates into the entity list of `chunk`, which the model keeps unread
/// and storage saves where vanilla reads it. The spawning of the world reads it too.
pub(super) fn write_mobs(
    chunk: &mut Chunk,
    data: &ChunkData,
    encode: EncodeBlockEntity,
) -> Result<(), String> {
    let mobs = data
        .entities()
        .iter()
        .filter_map(|entity| match entity {
            StructureEntity::Mob { nbt, .. } => Some(mob_nbt(nbt, encode)),
            _ => None,
        })
        .collect::<Result<Vec<_>, _>>()?;
    add_entities(&mut chunk.opaque, mobs).map_err(|e| e.to_string())
}

fn mob_nbt(nbt: &Compound, encode: EncodeBlockEntity) -> Result<NbtCompound, String> {
    // Two mobs of a template may share a block, so the exact place fixes the UUID. No hung
    // entity or stand has the face 7.
    let at = |i: usize| match nbt.get("Pos") {
        Some(Tag::List(at)) => match at.get(i) {
            Some(Tag::Double(v)) => java::d2i((v * 32.0).floor()),
            _ => 0,
        },
        _ => 0,
    };
    let mut nbt = nbt.clone();
    let uuid = uuid_tag(hung_uuid([at(0), at(1), at(2)], 7));
    nbt.insert("UUID".into(), uuid);
    let bytes = encode(&nbt);
    NbtCompound::decode_stored(&mut bytes.as_slice()).map_err(|e| e.to_string())
}

fn uuid_tag(uuid: [u8; 16]) -> Tag {
    let parts = uuid.as_chunks::<4>().0.iter();
    Tag::IntArray(parts.map(|part| i32::from_be_bytes(*part)).collect())
}

fn armor_stand(
    block: [i32; 3],
    nbt: &Compound,
    encode: EncodeBlockEntity,
    read: ReadPlacedEntity,
) -> Option<SavedPlaced> {
    let mut nbt = nbt.clone();
    // No hung entity has the face 6, so a stand in the block of a frame differs from it.
    let uuid = hung_uuid(block, 6);
    nbt.insert("UUID".into(), uuid_tag(uuid));
    read(&encode(&nbt))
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
