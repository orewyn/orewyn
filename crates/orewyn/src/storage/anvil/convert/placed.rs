//! The armour stands, item frames and paintings in the entity list of a chunk, which travels
//! under [`ENTITIES_KEY`].

use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::{Frame, PlacedBody, SavedPlaced, Stand};

use super::bad;
use super::equipment::{SLOTS, worn};
use crate::storage::anvil::ENTITIES_KEY;
use crate::storage::anvil::entity::{ArmorStand, Entity, Family, ItemFrame, Painting};
use crate::storage::anvil::error::AnvilError;

const STAND: &str = "minecraft:armor_stand";
const FRAME: &str = "minecraft:item_frame";
const GLOW_FRAME: &str = "minecraft:glow_item_frame";
const PAINTING: &str = "minecraft:painting";
/// The key of what plugins store on one. Not the `orewyn` compound, which marks the entities
/// that the kernel runs.
const VALUES: &str = "orewyn:data";

/// The keys of `Pose`, in the order of [`Stand::pose`].
const LIMBS: [&str; 6] = ["Head", "Body", "LeftArm", "RightArm", "LeftLeg", "RightLeg"];
/// The faces of a painting's `facing`, which counts south, west, north, east.
const FLAT: [u8; 4] = [3, 4, 2, 5];

/// Takes them out of the entity list. One that cannot be read stays where it is.
pub(super) fn read(chunk: &mut NbtCompound) -> Option<Vec<SavedPlaced>> {
    let Some(Nbt::List(list)) = chunk.get(ENTITIES_KEY) else {
        return None;
    };
    let mut placed = Vec::new();
    let mut others = Vec::new();
    for item in list.items() {
        match item.as_compound().and_then(one) {
            Some(p) => placed.push(p),
            None => others.push(item.clone()),
        }
    }
    if placed.is_empty() {
        return None;
    }
    // A subset of a list of compounds is one too.
    chunk.insert(ENTITIES_KEY, Nbt::List(NbtList::new(others).ok()?));
    Some(placed)
}

/// The network NBT of a compound; empty for none.
fn bytes(nbt: Option<&NbtCompound>) -> Vec<u8> {
    nbt.map(encode_to_vec).unwrap_or_default()
}

/// The armour stand, item frame or painting that the network NBT of one entity holds.
#[must_use]
pub fn placed_entity(mut nbt: &[u8]) -> Option<SavedPlaced> {
    one(&NbtCompound::decode_stored(&mut nbt).ok()?)
}

/// The compound of one entity: what it was loaded with, or what it is, under the
/// position, rotation, UUID and, where it hangs, the block and face that `placed` has now.
#[must_use]
pub(super) fn saved_entity(placed: &SavedPlaced) -> Option<NbtCompound> {
    let mut entity = Entity::decode(&compound(placed, "a structure").ok()?);
    entity.base.uuid = Some(uuid_ints(placed.uuid));
    entity.base.pos = Some(placed.position);
    entity.base.rotation = Some(placed.rotation);
    match (&mut entity.family, &placed.body) {
        (Family::ItemFrame(f), PlacedBody::Frame(now)) => {
            f.block_pos = Some(now.block);
            f.facing = i8::try_from(now.facing).ok();
        }
        (Family::Painting(p), PlacedBody::Painting { block, facing, .. }) => {
            p.block_pos = Some(*block);
            let flat = FLAT.iter().position(|f| f == facing);
            p.facing = flat.and_then(|f| i8::try_from(f).ok());
        }
        _ => {}
    }
    Some(entity.encode())
}

/// The stand `placed`, which the running world made, with the keys of `data` on it. Where
/// and which it is stays.
pub(in crate::storage::anvil) fn stand_with(
    placed: &SavedPlaced,
    data: &NbtCompound,
) -> Option<SavedPlaced> {
    let mut entity = compound(placed, "a stand").ok()?;
    for (key, value) in data.iter() {
        if !matches!(key, "id" | "UUID" | "Pos" | "Rotation") {
            entity.insert(key.to_owned(), value.clone());
        }
    }
    one(&entity)
}

fn uuid_ints(uuid: [u8; 16]) -> [i32; 4] {
    let mut out = [0; 4];
    for (out, part) in out.iter_mut().zip(uuid.as_chunks::<4>().0) {
        *out = i32::from_be_bytes(*part);
    }
    out
}

pub(super) fn one(nbt: &NbtCompound) -> Option<SavedPlaced> {
    let entity = Entity::decode(nbt);
    let glowing = entity.id.as_deref() == Some(GLOW_FRAME);
    let body = match &entity.family {
        Family::ArmorStand(s) => PlacedBody::Stand(Box::new(stand(s))),
        Family::ItemFrame(f) => PlacedBody::Frame(Frame {
            glowing,
            block: f.block_pos?,
            facing: u8::try_from(f.facing.unwrap_or_default()).ok()?,
            item: bytes(f.item.as_ref()),
            turn: u8::try_from(f.item_rotation.unwrap_or_default()).unwrap_or_default(),
            invisible: f.invisible.unwrap_or_default(),
        }),
        Family::Painting(p) => PlacedBody::Painting {
            block: p.block_pos?,
            facing: *FLAT.get(usize::try_from(p.facing.unwrap_or_default()).ok()?)?,
            variant: p.variant.clone()?,
        },
        _ => return None,
    };
    let mut uuid = [0; 16];
    for (out, part) in uuid
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(entity.base.uuid?)
    {
        *out = part.to_be_bytes();
    }
    Some(SavedPlaced {
        uuid,
        position: entity.base.pos?,
        rotation: entity.base.rotation.unwrap_or_default(),
        body,
        nbt: encode_to_vec(nbt),
        values: match nbt.get(VALUES) {
            Some(Nbt::ByteArray(v)) => v.iter().map(|b| b.cast_unsigned()).collect(),
            _ => Vec::new(),
        },
    })
}

fn stand(s: &ArmorStand) -> Stand {
    let pose = LIMBS.map(|limb| {
        let Some(Nbt::List(list)) = s.pose.as_ref()?.get(limb) else {
            return None;
        };
        match list.items() {
            [Nbt::Float(x), Nbt::Float(y), Nbt::Float(z)] => Some([*x, *y, *z]),
            _ => None,
        }
    });
    let equipment = SLOTS.map(|slot| {
        let stack = s.equipment.as_ref().and_then(|e| e.get(slot));
        bytes(stack.and_then(Nbt::as_compound))
    });
    let flags = [
        (s.small, Stand::SMALL),
        (s.show_arms, Stand::ARMS),
        (s.no_base_plate, Stand::NO_BASE_PLATE),
        (s.marker, Stand::MARKER),
    ];
    let flags = flags.iter().filter(|f| f.0 == Some(true));
    Stand {
        flags: flags.fold(0, |all, f| all | f.1),
        invisible: s.invisible.unwrap_or_default(),
        pose,
        equipment,
    }
}

/// Puts them back into the entity list.
pub(super) fn write(
    placed: Option<&[SavedPlaced]>,
    out: &mut NbtCompound,
    what: &str,
) -> Result<(), AnvilError> {
    let Some(placed) = placed else {
        return Ok(());
    };
    let mut items = match out.get(ENTITIES_KEY) {
        Some(Nbt::List(list)) => list.items().to_vec(),
        _ => Vec::new(),
    };
    for one in placed {
        items.push(Nbt::Compound(compound(one, what)?));
    }
    let list = NbtList::new(items).map_err(|e| bad(what, e.to_string()))?;
    out.insert(ENTITIES_KEY, Nbt::List(list));
    Ok(())
}

/// The loaded compound as it was, or that of an entity the running world made, with what
/// plugins store on it now.
fn compound(placed: &SavedPlaced, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut out = unmarked(placed, what)?;
    if placed.values.is_empty() {
        out.remove(VALUES);
    } else {
        let bytes = placed.values.iter().map(|b| b.cast_signed()).collect();
        out.insert(VALUES, Nbt::ByteArray(bytes));
    }
    Ok(out)
}

fn unmarked(placed: &SavedPlaced, what: &str) -> Result<NbtCompound, AnvilError> {
    if !placed.nbt.is_empty() {
        return NbtCompound::decode_stored(&mut placed.nbt.as_slice())
            .map_err(|e| bad(what, format!("a placed entity: {e}")));
    }
    let (id, family) = family(&placed.body);
    let mut entity = Entity {
        id: Some(id.to_owned()),
        family,
        ..Entity::default()
    };
    entity.base.uuid = Some(uuid_ints(placed.uuid));
    entity.base.pos = Some(placed.position);
    entity.base.motion = Some([0.0; 3]);
    entity.base.rotation = Some(placed.rotation);
    Ok(entity.encode())
}

/// The fields of an entity as placing it makes it: a plain stand, an empty frame.
fn family(body: &PlacedBody) -> (&'static str, Family) {
    match body {
        PlacedBody::Stand(s) => {
            let stand = ArmorStand {
                equipment: worn(s),
                ..ArmorStand::default()
            };
            (STAND, Family::ArmorStand(Box::new(stand)))
        }
        PlacedBody::Frame(f) => {
            // The stack of a frame that generation hung. Bytes that do not read leave it empty.
            let item = (!f.item.is_empty())
                .then(|| NbtCompound::decode_stored(&mut f.item.as_slice()).ok())
                .flatten();
            let frame = ItemFrame {
                block_pos: Some(f.block),
                facing: i8::try_from(f.facing).ok(),
                item,
                ..ItemFrame::default()
            };
            let id = if f.glowing { GLOW_FRAME } else { FRAME };
            (id, Family::ItemFrame(Box::new(frame)))
        }
        PlacedBody::Painting {
            block,
            facing,
            variant,
        } => {
            let flat = FLAT.iter().position(|f| f == facing);
            let painting = Painting {
                block_pos: Some(*block),
                facing: flat.and_then(|f| i8::try_from(f).ok()),
                variant: Some(variant.clone()),
            };
            (PAINTING, Family::Painting(Box::new(painting)))
        }
    }
}
