//! The entities of structures, from the generator's list to the chunk model.

use crate::vanilla::worldgen::math::java;
use orewyn_shared::world::{
    CartKind, Chunk, Compound, Frame, PlacedBody, SavedCart, SavedEntity, SavedPlaced, Tag,
    hanging_middle, hanging_rotation,
};

use super::{EncodeBlockEntity, ReadPlacedEntity, ReadSavedMob};
use crate::vanilla::worldgen::features::{ChunkData, StructureEntity};

/// Writes the entities that structures placed into `chunk`: each chest minecart where vanilla
/// spawns it, at the middle of the block of its rail, each item frame hung in its block,
/// each armour stand of a template and each end crystal. Without `read`, the stands are left out.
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
            StructureEntity::EndCrystal { block, yaw } => placed.push(end_crystal(block, yaw)),
            // Read by `mobs`.
            StructureEntity::Mob { .. } => {}
        }
    }
    chunk.minecarts = (!carts.is_empty()).then_some(carts);
    if !placed.is_empty() {
        chunk.placed.get_or_insert_default().extend(placed);
    }
}

/// The mobs of templates, which the running world takes up with their chunk. As in vanilla,
/// a structure's mob is persistent: it neither despawns nor counts towards a cap.
pub(super) fn mobs(
    data: &ChunkData,
    encode: EncodeBlockEntity,
    read: ReadSavedMob,
) -> Vec<SavedEntity> {
    data.entities()
        .iter()
        .filter_map(|entity| match entity {
            StructureEntity::Mob { nbt, .. } => read(&mob_data(nbt, encode)),
            _ => None,
        })
        .map(|mob| SavedEntity {
            persistent: true,
            ..mob
        })
        .collect()
}

fn mob_data(nbt: &Compound, encode: EncodeBlockEntity) -> Vec<u8> {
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
    encode(&nbt)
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
        values: Vec::new(),
    }
}

fn end_crystal(block: [i32; 3], yaw: f32) -> SavedPlaced {
    let [x, y, z] = block.map(f64::from);
    SavedPlaced {
        // No hung entity, stand or mob has the face 8.
        uuid: hung_uuid(block, 8),
        position: [x + 0.5, y, z + 0.5],
        rotation: [yaw, 0.0],
        body: PlacedBody::Crystal {
            show_bottom: true,
            beam: None,
        },
        nbt: Vec::new(),
        values: Vec::new(),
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
