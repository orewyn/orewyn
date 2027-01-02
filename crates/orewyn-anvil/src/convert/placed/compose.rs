//! The compound of one placed entity, as it goes to disk.

use crate::model::appearance::DYES;
use crate::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::{PlacedBody, SavedPlaced};

use super::super::bad;
use super::super::equipment::worn;
use super::{CRYSTAL, CUSHION, FLAT, FRAME, GLOW_FRAME, PAINTING, PLUGIN_VALUES, STAND, block_of};
use crate::entity::{ArmorStand, Cushion, EndCrystal, Entity, Family, ItemFrame, Painting};
use crate::error::AnvilError;
use crate::tag::uuid_ints;

/// The loaded compound as it was, or that of an entity the running world made, with what
/// plugins store on it now.
pub(super) fn compound(placed: &SavedPlaced, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut out = unmarked(placed, what)?;
    turned(&mut out, placed.rotation.into(), what)?;
    moved(&mut out, placed, what)?;
    if placed.values.is_empty() {
        out.remove(PLUGIN_VALUES);
    } else {
        let bytes = placed.values.iter().map(|b| b.cast_signed()).collect();
        out.insert(PLUGIN_VALUES, Nbt::ByteArray(bytes));
    }
    Ok(out)
}

/// Notes a turn since the compound was loaded: a plugin turns stands.
fn turned(out: &mut NbtCompound, rotation: [f32; 2], what: &str) -> Result<(), AnvilError> {
    let saved = Entity::decode(out).base.rotation.unwrap_or_default();
    // By the bits: any change at all is written.
    if saved.map(f32::to_bits) != rotation.map(f32::to_bits) {
        let list = NbtList::new(rotation.map(Nbt::Float).to_vec());
        out.insert(
            "Rotation",
            Nbt::List(list.map_err(|e| bad(what, e.to_string()))?),
        );
    }
    Ok(())
}

/// Notes a move since the compound was loaded: a teleport moves what is placed.
fn moved(out: &mut NbtCompound, placed: &SavedPlaced, what: &str) -> Result<(), AnvilError> {
    let saved = Entity::decode(out).base.pos;
    // By the bits, as a turn.
    let position = <[f64; 3]>::from(placed.position);
    if saved.map(|p| p.map(f64::to_bits)) == Some(position.map(f64::to_bits)) {
        return Ok(());
    }
    let list = NbtList::new(position.map(Nbt::Double).to_vec());
    out.insert(
        "Pos",
        Nbt::List(list.map_err(|e| bad(what, e.to_string()))?),
    );
    let block = match &placed.body {
        PlacedBody::Frame(f) => f.block,
        PlacedBody::Painting { block, .. } => *block,
        PlacedBody::Cushion { .. } => block_of(placed.position.into()).into(),
        PlacedBody::Stand(_) | PlacedBody::Crystal { .. } => return Ok(()),
    };
    out.insert("block_pos", Nbt::IntArray(<[i32; 3]>::from(block).to_vec()));
    Ok(())
}

fn unmarked(placed: &SavedPlaced, what: &str) -> Result<NbtCompound, AnvilError> {
    if !placed.nbt.is_empty() {
        return NbtCompound::decode_stored(&mut placed.nbt.as_slice())
            .map_err(|e| bad(what, format!("a placed entity: {e}")));
    }
    let (id, family) = family(placed);
    let mut entity = Entity {
        id: Some(id.to_owned()),
        family,
        ..Entity::default()
    };
    entity.base.uuid = Some(uuid_ints(placed.uuid));
    entity.base.pos = Some(placed.position.into());
    entity.base.motion = Some([0.0; 3]);
    entity.base.rotation = Some(placed.rotation.into());
    Ok(entity.encode())
}

/// The fields of an entity as placing it makes it: a plain stand, an empty frame.
fn family(placed: &SavedPlaced) -> (&'static str, Family) {
    match &placed.body {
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
                block_pos: Some(f.block.into()),
                facing: i8::try_from(f.facing).ok(),
                item,
                item_rotation: (f.turn != 0).then(|| f.turn.cast_signed()),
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
                block_pos: Some((*block).into()),
                facing: flat.and_then(|f| i8::try_from(f).ok()),
                variant: Some(variant.clone()),
            };
            (PAINTING, Family::Painting(Box::new(painting)))
        }
        PlacedBody::Crystal { show_bottom, beam } => {
            let crystal = EndCrystal {
                show_bottom: Some(*show_bottom),
                beam_target: beam.map(<[i32; 3]>::from),
            };
            (CRYSTAL, Family::EndCrystal(Box::new(crystal)))
        }
        PlacedBody::Cushion { color } => {
            let cushion = Cushion {
                block_pos: Some(block_of(placed.position.into())),
                color: DYES.get(usize::from(*color)).map(|&c| c.to_owned()),
            };
            (CUSHION, Family::Cushion(Box::new(cushion)))
        }
    }
}
