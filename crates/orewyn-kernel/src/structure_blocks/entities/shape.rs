//! The box that each entity of a structure takes up, and how it turns.

use orewyn_shared::world::behaviour::{StructureMirror, StructureRotation};
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{PlacedBody, SavedEntity, SavedPlaced, Stand, normal};

use crate::kernel::crystal;
use crate::kernel::entities::living_size;
use crate::kernel::structure_blocks::Stamp;

/// The hit box of an armour stand or a hanging entity of `size` blocks.
pub(crate) fn placed_box(placed: &SavedPlaced, size: [u8; 2]) -> Aabb {
    let [x, y, z] = placed_sides(placed, size);
    let at = placed.position;
    // A hanging entity is placed by its middle, and every other one by its feet.
    let below = if placed.hangs().is_some() {
        y / 2.0
    } else {
        0.0
    };
    Aabb {
        min: [at.x - x / 2.0, at.y - below, at.z - z / 2.0].into(),
        max: [at.x + x / 2.0, at.y - below + y, at.z + z / 2.0].into(),
    }
}

/// The width and height of that box, exact: the wider of its sides on the ground, and how
/// high it is.
pub(crate) fn placed_size(placed: &SavedPlaced, size: [u8; 2]) -> [f64; 2] {
    let [x, y, z] = placed_sides(placed, size);
    [x.max(z), y]
}

/// How long the box is along each axis.
fn placed_sides(placed: &SavedPlaced, [width, height]: [u8; 2]) -> [f64; 3] {
    let Some((_, face)) = placed.hangs() else {
        let (width, height) = match &placed.body {
            PlacedBody::Stand(s) if s.flags & Stand::MARKER != 0 => (0.0, 0.0),
            PlacedBody::Stand(s) if s.flags & Stand::SMALL != 0 => (0.25, 0.987_5),
            PlacedBody::Crystal { .. } => (crystal::SIZE, crystal::SIZE),
            PlacedBody::Cushion { .. } => (1.0, 0.25),
            _ => (0.5, 1.975),
        };
        return [width, height, width];
    };
    let (width, height) = match placed.body {
        PlacedBody::Frame(_) => (0.75, 0.75),
        _ => (f64::from(width), f64::from(height)),
    };
    // Thin along the face; a frame on a floor or a ceiling is as deep as it is high.
    match <[i32; 3]>::from(normal(face)).map(|v| v != 0) {
        [true, ..] => [1.0 / 16.0, height, width],
        [_, true, _] => [width, 1.0 / 16.0, height],
        _ => [width, height, 1.0 / 16.0],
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
    let to = how.mirror.apply(how.rotation.apply(normal(face).into()));
    (0..6).find(|&f| normal(f) == to.into()).unwrap_or(face)
}
