//! Where the entities of a structure are, the box that each takes up, and how they move
//! and turn.

use orewyn_shared::world::behaviour::{Pos, StructureMirror, StructureRotation};
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{PlacedBody, SavedEntity, SavedPlaced, Stand, normal};

use crate::kernel::entities::living_size;
use crate::kernel::structure_blocks::Stamp;
use crate::model::StructureThing;

/// Where an entity is saved.
pub(super) fn position(thing: &StructureThing) -> [f64; 3] {
    match thing {
        StructureThing::Placed(e) => e.position,
        StructureThing::Cart(e) => e.position,
        StructureThing::Fall(e) => e.position,
        StructureThing::Entity(e) => e.position,
    }
}

/// The block that an entity is in: the one that it occupies, for one that hangs.
pub(super) fn block_of(thing: &StructureThing) -> Pos {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    let floor = position(thing).map(|v| v.floor() as i32);
    match thing {
        StructureThing::Placed(e) => e.hangs().map_or(floor, |(block, _)| block),
        _ => floor,
    }
}

/// Moves an entity, and those that ride it, by `to`.
pub(super) fn moved(thing: &mut StructureThing, to: impl Fn([f64; 3]) -> [f64; 3]) {
    match thing {
        StructureThing::Placed(e) => e.position = to(e.position),
        StructureThing::Cart(e) => e.position = to(e.position),
        StructureThing::Fall(e) => e.position = to(e.position),
        StructureThing::Entity(e) => each(e, &mut |e| e.position = to(e.position)),
    }
}

/// Does `change` to an entity and to those that ride it.
pub(super) fn each(entity: &mut SavedEntity, change: &mut impl FnMut(&mut SavedEntity)) {
    change(entity);
    for rider in &mut entity.passengers {
        each(rider, change);
    }
}

/// The hit box of an armour stand or a hanging entity of `size` blocks.
pub(super) fn placed_box(placed: &SavedPlaced, [width, height]: [u8; 2]) -> Aabb {
    let at = placed.position;
    let Some((_, face)) = placed.hangs() else {
        let (width, height) = match &placed.body {
            PlacedBody::Stand(s) if s.flags & Stand::MARKER != 0 => (0.0, 0.0),
            PlacedBody::Stand(s) if s.flags & Stand::SMALL != 0 => (0.25, 0.987_5),
            _ => (0.5, 1.975),
        };
        return Aabb::of_entity(at, width, height);
    };
    let (width, height) = match placed.body {
        PlacedBody::Frame(_) => (0.75, 0.75),
        _ => (f64::from(width), f64::from(height)),
    };
    // Thin along the face; a frame on a floor or a ceiling is as deep as it is high.
    let out = normal(face);
    let half = match out.map(|v| v != 0) {
        [true, ..] => [1.0 / 32.0, height / 2.0, width / 2.0],
        [_, true, _] => [width / 2.0, 1.0 / 32.0, height / 2.0],
        _ => [width / 2.0, height / 2.0, 1.0 / 32.0],
    };
    Aabb {
        min: [0, 1, 2].map(|i| at[i] - half[i]),
        max: [0, 1, 2].map(|i| at[i] + half[i]),
    }
}

/// The hit box of a stored entity that the running world does not run.
pub(super) fn dormant_box(entity: &SavedEntity) -> Aabb {
    let size = living_size(&entity.kind);
    let (width, height) = size.map_or((0.0, 0.0), |s| (s.0.into(), s.1.into()));
    Aabb::of_entity(entity.position, width, height)
}

/// A point of a structure, from its corner, flipped and then turned with the blocks.
pub(super) fn turned_point([x, y, z]: [f64; 3], how: &Stamp) -> [f64; 3] {
    let (x, z) = match how.mirror {
        StructureMirror::None => (x, z),
        StructureMirror::LeftRight => (x, 1.0 - z),
        StructureMirror::FrontBack => (1.0 - x, z),
    };
    let (x, z) = match how.rotation {
        StructureRotation::None => (x, z),
        StructureRotation::Clockwise90 => (1.0 - z, x),
        StructureRotation::Half => (1.0 - x, 1.0 - z),
        StructureRotation::Counterclockwise90 => (z, 1.0 - x),
    };
    [x, y, z]
}

/// Vanilla's `rotate(…) + mirror(…) - getYRot()`.
pub(super) fn turned_yaw(yaw: f32, how: &Stamp) -> f32 {
    let wrapped = (yaw + 180.0).rem_euclid(360.0) - 180.0;
    let turn = match how.rotation {
        StructureRotation::None => 0.0,
        StructureRotation::Clockwise90 => 90.0,
        StructureRotation::Half => 180.0,
        StructureRotation::Counterclockwise90 => 270.0,
    };
    let mirrored = match how.mirror {
        StructureMirror::None => wrapped,
        StructureMirror::LeftRight => 180.0 - wrapped,
        StructureMirror::FrontBack => -wrapped,
    };
    wrapped + turn + mirrored - yaw
}

/// The face that a hanging entity of a structure turns to: as vanilla, turned first and
/// then flipped, unlike the blocks.
pub(super) fn turned_face(face: u8, how: &Stamp) -> u8 {
    let to = how.mirror.apply(how.rotation.apply(normal(face)));
    (0..6).find(|&f| normal(f) == to).unwrap_or(face)
}
