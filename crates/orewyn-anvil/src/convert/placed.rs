//! The armour stands, item frames, paintings, end crystals and cushions in the entity list of a chunk.

mod compose;

use compose::compound;

use crate::model::appearance::DYES;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::{Frame, PlacedBody, SavedPlaced, Stand};

use super::entity_list;
use super::equipment::SLOTS;
use crate::entity::{ArmorStand, Entity, Family};
use crate::error::AnvilError;
use crate::tag::uuid_ints;

const STAND: &str = "minecraft:armor_stand";
const FRAME: &str = "minecraft:item_frame";
const GLOW_FRAME: &str = "minecraft:glow_item_frame";
const PAINTING: &str = "minecraft:painting";
const CRYSTAL: &str = "minecraft:end_crystal";
const CUSHION: &str = "minecraft:cushion";
/// The key of what plugins store on one. Not the `orewyn` compound, which marks the entities
/// that the kernel runs.
pub(crate) const PLUGIN_VALUES: &str = "orewyn:data";

/// The keys of `Pose`, in the order of [`Stand::pose`].
const LIMBS: [&str; 6] = ["Head", "Body", "LeftArm", "RightArm", "LeftLeg", "RightLeg"];
/// The faces of a painting's `facing`, which counts south, west, north, east.
const FLAT: [u8; 4] = [3, 4, 2, 5];

/// Takes them out of the entity list. One that cannot be read stays where it is.
pub(super) fn read(chunk: &mut NbtCompound) -> Option<Vec<SavedPlaced>> {
    entity_list::take(chunk, one)
}

/// The network NBT of a compound; empty for none.
fn bytes(nbt: Option<&NbtCompound>) -> Vec<u8> {
    nbt.map(encode_to_vec).unwrap_or_default()
}

/// The compound of one entity: what it was loaded with, or what it is, under the
/// position, rotation, UUID and, where it hangs, the block and face that `placed` has now.
#[must_use]
pub(crate) fn saved_entity(placed: &SavedPlaced) -> Option<NbtCompound> {
    let mut entity = Entity::decode(&compound(placed, "a structure").ok()?);
    entity.base.uuid = Some(uuid_ints(placed.uuid));
    entity.base.pos = Some(placed.position.into());
    entity.base.rotation = Some(placed.rotation.into());
    match (&mut entity.family, &placed.body) {
        (Family::ItemFrame(f), PlacedBody::Frame(now)) => {
            f.block_pos = Some(now.block.into());
            f.facing = i8::try_from(now.facing).ok();
        }
        (Family::Painting(p), PlacedBody::Painting { block, facing, .. }) => {
            p.block_pos = Some((*block).into());
            let flat = FLAT.iter().position(|f| f == facing);
            p.facing = flat.and_then(|f| i8::try_from(f).ok());
        }
        (Family::Cushion(c), PlacedBody::Cushion { .. }) => {
            c.block_pos = Some(block_of(placed.position.into()));
        }
        _ => {}
    }
    Some(entity.encode())
}

/// The stand `placed`, which the running world made, with the keys of `data` on it. Where
/// and which it is stays.
pub(crate) fn stand_with(placed: &SavedPlaced, data: &NbtCompound) -> Option<SavedPlaced> {
    let mut entity = compound(placed, "a stand").ok()?;
    for (key, value) in data.iter() {
        if !matches!(key, "id" | "UUID" | "Pos" | "Rotation") {
            entity.insert(key.to_owned(), value.clone());
        }
    }
    one(&entity)
}

pub(crate) fn one(nbt: &NbtCompound) -> Option<SavedPlaced> {
    let entity = Entity::decode(nbt);
    let glowing = entity.id.as_deref() == Some(GLOW_FRAME);
    let body = match &entity.family {
        Family::ArmorStand(s) => PlacedBody::Stand(Box::new(stand(s))),
        Family::ItemFrame(f) => PlacedBody::Frame(Frame {
            glowing,
            block: f.block_pos?.into(),
            facing: u8::try_from(f.facing.unwrap_or_default()).ok()?,
            item: bytes(f.item.as_ref()),
            turn: u8::try_from(f.item_rotation.unwrap_or_default()).unwrap_or_default(),
            invisible: f.invisible.unwrap_or_default(),
        }),
        Family::Painting(p) => PlacedBody::Painting {
            block: p.block_pos?.into(),
            facing: *FLAT.get(usize::try_from(p.facing.unwrap_or_default()).ok()?)?,
            variant: p.variant.clone()?,
        },
        Family::EndCrystal(c) => PlacedBody::Crystal {
            show_bottom: c.show_bottom.unwrap_or(true),
            beam: c.beam_target.map(Into::into),
        },
        Family::Cushion(c) => PlacedBody::Cushion {
            color: color(c.color.as_deref()),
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
        position: entity.base.pos?.into(),
        rotation: entity.base.rotation.unwrap_or_default().into(),
        body,
        nbt: encode_to_vec(nbt),
        values: match nbt.get(PLUGIN_VALUES) {
            Some(Nbt::ByteArray(v)) => v.iter().map(|b| b.cast_unsigned()).collect(),
            _ => Vec::new(),
        },
    })
}

/// The block that a point is in.
fn block_of(position: [f64; 3]) -> [i32; 3] {
    position.map(|v| {
        #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
        let block = v.floor() as i32;
        block
    })
}

/// The number of a dye colour. As vanilla, what names none is white.
fn color(name: Option<&str>) -> u8 {
    let at = name.and_then(|n| DYES.iter().position(|d| *d == n));
    at.and_then(|i| u8::try_from(i).ok()).unwrap_or_default()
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
    entity_list::append(placed, out, what, |one| compound(one, what))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::NbtList;

    #[test]
    fn a_cushion_that_vanilla_saved_is_read_and_written_back() {
        let ints = |v: [i32; 3]| Nbt::IntArray(v.to_vec());
        let mut saved = NbtCompound::new();
        saved.insert("id", Nbt::String(CUSHION.to_owned()));
        saved.insert("UUID", Nbt::IntArray(vec![1, 2, 3, 4]));
        let pos = [2.5, 63.0, -1.5].map(Nbt::Double).to_vec();
        saved.insert("Pos", Nbt::List(NbtList::new(pos).unwrap_or_default()));
        saved.insert("block_pos", ints([2, 63, -2]));
        saved.insert("color", Nbt::String("red".to_owned()));
        let placed = one(&saved);
        assert!(matches!(
            placed.as_ref().map(|p| &p.body),
            Some(PlacedBody::Cushion { color: 14 })
        ));
        let written = placed.as_ref().and_then(saved_entity);
        let block = written.as_ref().and_then(|w| w.get("block_pos"));
        assert_eq!(block, Some(&ints([2, 63, -2])));
    }
}
