//! The entities of a template: armour stands
//! ([ADR-0428](../../../../../../../../docs/adr/ADR-0428-template-armour-stands.md)) and mobs
//! ([ADR-0277](../../../../../../../../docs/adr/ADR-0277-plugin-mobs-of-structure-templates.md)).
//! Cushions are left out.

use orewyn_shared::world::tag::from_json;
use orewyn_shared::world::{Compound, Tag, normal};
use serde_json::Value;

use super::bad;
use super::settings::Placement;
use super::triple;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::StructureEntity;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::structure::{Mirror, Rotation};

/// One entity of a template, at a position relative to its low corner.
pub(super) struct Entity {
    pos: [f64; 3],
    /// The block that decides which chunk places it.
    block: [i32; 3],
    nbt: Compound,
    stand: bool,
}

/// The armour stands and mobs of the template `json`.
pub(super) fn parse(json: &Value) -> Result<Vec<Entity>, DataError> {
    let mut out = Vec::new();
    for entry in json["entities"].as_array().into_iter().flatten() {
        let Some(Tag::Compound(nbt)) = from_json(&entry["nbt"]) else {
            return Err(bad("template entity data"));
        };
        let stand = match nbt.get("id") {
            Some(Tag::String(id)) if id != "minecraft:cushion" => id == "minecraft:armor_stand",
            _ => continue,
        };
        let at = |i: usize| entry["pos"][i].as_f64();
        let (Some(x), Some(y), Some(z)) = (at(0), at(1), at(2)) else {
            return Err(bad("template entity position"));
        };
        out.push(Entity {
            pos: [x, y, z],
            block: triple(&entry["blockPos"])?,
            nbt,
            stand,
        });
    }
    Ok(out)
}

/// Adds the entities whose block is inside the bounds, moved and turned with the blocks.
pub(super) fn place(ctx: &mut Ctx, entities: &[Entity], at: [i32; 3], placement: &Placement) {
    for entity in entities {
        let turned = placement.transform(entity.block);
        let block = [0, 1, 2].map(|i| at[i] + turned[i]);
        if !placement.allows(block) {
            continue;
        }
        let moved = transform(entity.pos, placement);
        let pos = [0, 1, 2].map(|i| f64::from(at[i]) + moved[i]);
        let mut nbt = entity.nbt.clone();
        let pos = pos.into_iter().map(Tag::Double).collect();
        nbt.insert("Pos".into(), Tag::List(pos));
        if let Some(Tag::List(rotation)) = nbt.get_mut("Rotation")
            && let Some(Tag::Float(yaw)) = rotation.first_mut()
        {
            *yaw = turn(*yaw, placement);
        }
        hang(&mut nbt, block, placement);
        ctx.region.add_entity(if entity.stand {
            StructureEntity::ArmorStand { block, nbt }
        } else {
            StructureEntity::Mob { block, nbt }
        });
    }
}

/// The faces that a painting's `facing` counts: south, west, north and east.
const FLAT: [u8; 4] = [3, 4, 2, 5];

/// Moves an item frame or a painting to `block`, and turns the face that it hangs on.
fn hang(nbt: &mut Compound, block: [i32; 3], placement: &Placement) {
    let Some(Tag::String(id)) = nbt.get("id") else {
        return;
    };
    match id.as_str() {
        "minecraft:item_frame" | "minecraft:glow_item_frame" => {
            if let Some(Tag::Byte(face)) = nbt.get_mut("Facing") {
                *face = turned_face(face.cast_unsigned(), placement).cast_signed();
            }
        }
        "minecraft:painting" => {
            if let Some(Tag::Byte(side)) = nbt.get_mut("facing")
                && let Some(&face) = FLAT.get(usize::from(side.cast_unsigned()))
            {
                let turned = turned_face(face, placement);
                let at = FLAT.iter().position(|f| *f == turned);
                *side = at.and_then(|at| i8::try_from(at).ok()).unwrap_or(*side);
            }
        }
        _ => return,
    }
    nbt.insert("block_pos".into(), Tag::IntArray(block.to_vec()));
}

/// The face that rotating, then mirroring a hanging entity makes of `face`.
fn turned_face(face: u8, placement: &Placement) -> u8 {
    let turned = placement
        .mirror
        .apply(placement.rotation.apply(normal(face).into()));
    (0..6)
        .find(|&to| normal(to) == turned.into())
        .unwrap_or(face)
}

/// The transform of a point: as of a block, but about the middle of blocks.
fn transform([mut x, y, mut z]: [f64; 3], placement: &Placement) -> [f64; 3] {
    match placement.mirror {
        Mirror::None => {}
        Mirror::LeftRight => z = 1.0 - z,
        Mirror::FrontBack => x = 1.0 - x,
    }
    let [px, _, pz] = placement.pivot.map(f64::from);
    match placement.rotation {
        Rotation::None => [x, y, z],
        Rotation::Clockwise90 => [px + pz + 1.0 - z, y, pz - px + x],
        Rotation::Clockwise180 => [px + px + 1.0 - x, y, pz + pz + 1.0 - z],
        Rotation::Counterclockwise90 => [px - pz + z, y, px + pz + 1.0 - x],
    }
}

/// A yaw in degrees, rotated and then mirrored.
fn turn(yaw: f32, placement: &Placement) -> f32 {
    let wrapped = (yaw + 180.0).rem_euclid(360.0) - 180.0;
    let turned = wrapped
        + match placement.rotation {
            Rotation::None => 0.0,
            Rotation::Clockwise90 => 90.0,
            Rotation::Clockwise180 => 180.0,
            Rotation::Counterclockwise90 => 270.0,
        };
    let mirrored = match placement.mirror {
        Mirror::None => wrapped,
        Mirror::LeftRight => 180.0 - wrapped,
        Mirror::FrontBack => -wrapped,
    };
    turned + (mirrored - yaw)
}

#[cfg(test)]
mod tests {
    use super::{Placement, Rotation, transform, turn, turned_face};

    #[test]
    fn points_and_yaws_turn_as_vanillas_do() {
        let turned = |rotation| Placement::new(rotation, &[]);
        let at = [2.5, 1.0, 1.25];
        let cw = turned(Rotation::Clockwise90);
        assert_eq!(transform(at, &cw), [-0.25, 1.0, 2.5]);
        let half = turned(Rotation::Clockwise180);
        assert_eq!(transform(at, &half), [-1.5, 1.0, -0.25]);
        let ccw = turned(Rotation::Counterclockwise90);
        assert_eq!(transform(at, &ccw), [1.25, 1.0, -1.5]);
        assert!((turn(90.0, &ccw) - 360.0).abs() < f32::EPSILON);
        assert!((turn(45.0, &turned(Rotation::None)) - 45.0).abs() < f32::EPSILON);
        // North turns to east; up stays up.
        assert_eq!([turned_face(2, &cw), turned_face(1, &cw)], [5, 1]);
    }
}
