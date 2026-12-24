//! The mobs of a template (`StructureTemplate.placeEntities`).
//!
//! ponytail: only the type, place and heading of a mob are kept, not the rest of its data (a
//! villager's trades), which the converted templates hold without tag types. Upgrade path:
//! `extract-data` writes entity data as it writes block data.

use std::sync::Arc;

use serde_json::Value;

use super::settings::Placement;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::region::{StructureEntity, TemplateMob};
use crate::vanilla::worldgen::math::java;

/// The living entities of a converted template. Armour stands have health too, but they are
/// furniture and lose their equipment without the rest of their data.
pub(super) fn read(json: &Value) -> Result<Vec<TemplateMob>, DataError> {
    let entities = json["entities"].as_array().into_iter().flatten();
    entities
        .filter(|e| {
            let nbt = &e["nbt"];
            !nbt["Health"].is_null() && nbt["id"] != "minecraft:armor_stand"
        })
        .map(|e| {
            let number = |v: &Value| v.as_f64().ok_or_else(|| bad("template entity"));
            let at = |i: usize| number(&e["pos"][i]);
            let kind = e["nbt"]["id"].as_str();
            Ok(TemplateMob {
                kind: Arc::from(kind.ok_or_else(|| bad("template entity"))?),
                position: [at(0)?, at(1)?, at(2)?],
                yaw: java::d2f(number(&e["nbt"]["Rotation"][0])?),
            })
        })
        .collect()
}

/// Adds `mobs` to the world, mirrored and turned as the blocks of their template are.
pub(super) fn place(ctx: &mut Ctx, mobs: &[TemplateMob], at: [i32; 3], placement: &Placement) {
    for mob in mobs {
        let placed = turned(mob, at, placement);
        if placement.allows(placed.position.map(|c| java::d2i(c.floor()))) {
            ctx.region.add_entity(StructureEntity::Mob(placed));
        }
    }
}

/// `mob` where it stands when its template is placed at `at`.
fn turned(mob: &TemplateMob, at: [i32; 3], placement: &Placement) -> TemplateMob {
    // Where the block at the origin goes, and the directions that x and z turn into.
    let origin = placement.transform([0, 0, 0]);
    let axis = |to: [i32; 3]| {
        let to = placement.transform(to);
        [to[0] - origin[0], to[2] - origin[2]].map(f64::from)
    };
    let (east, south) = (axis([1, 0, 0]), axis([0, 0, 1]));
    let turn = |x: f64, z: f64| [0, 1].map(|i| east[i] * x + south[i] * z);
    let [x, y, z] = mob.position;
    // Positions are relative to block corners, turns are about block centres.
    let [dx, dz] = turn(x - 0.5, z - 0.5);
    let (sin, cos) = f64::from(mob.yaw).to_radians().sin_cos();
    let [fx, fz] = turn(-sin, cos);
    TemplateMob {
        kind: Arc::clone(&mob.kind),
        position: [
            f64::from(at[0] + origin[0]) + 0.5 + dx,
            f64::from(at[1]) + y,
            f64::from(at[2] + origin[2]) + 0.5 + dz,
        ],
        yaw: java::d2f((-fx).atan2(fz).to_degrees()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::{Placement, TemplateMob, read, turned};
    use crate::vanilla::worldgen::structure::Rotation;

    #[test]
    fn a_mob_turns_with_its_template() {
        let mob = TemplateMob {
            kind: Arc::from("minecraft:villager"),
            position: [2.5, 1.0, 1.25],
            yaw: 0.0,
        };
        let placement = Placement::new(Rotation::Clockwise90, &[]);
        let placed = turned(&mob, [10, 60, 20], &placement);
        // `StructureTemplate.transform` of a point: (px + pz + 1 - z, y, pz - px + x).
        assert_eq!(placed.position, [9.75, 61.0, 22.5]);
        assert!((placed.yaw - 90.0).abs() < 1e-4, "{}", placed.yaw);
    }

    #[test]
    fn only_living_entities_that_are_not_furniture_are_read() {
        let entity = |id: &str, health: Option<f64>| {
            let nbt = json!({"id": id, "Health": health, "Rotation": [0.0, 0.0]});
            json!({"pos": [0.5, 0.0, 0.5], "nbt": nbt})
        };
        let template = json!({"entities": [
            entity("minecraft:villager", Some(20.0)),
            entity("minecraft:armor_stand", Some(20.0)),
            entity("minecraft:item_frame", None),
        ]});
        let mobs = read(&template).unwrap_or_default();
        let kinds: Vec<&str> = mobs.iter().map(|m| &*m.kind).collect();
        assert_eq!(kinds, ["minecraft:villager"]);
    }
}
