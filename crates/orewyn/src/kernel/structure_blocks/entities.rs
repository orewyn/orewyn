//! The entities of a structure: what a save takes of the box, and where a load puts them.
//!
//! `ponytail:` armour stands, item frames and paintings only, found by the block that they
//! are in rather than by their box. Upgrade path: the other entities, with the codec of
//! each.

use orewyn_shared::world::behaviour::{Pos, StructureMirror, StructureRotation};
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{
    ChunkPos, PlacedBody, SavedPlaced, hanging_middle, hanging_rotation, normal,
};
use uuid::Uuid;

use super::Stamp;
use crate::kernel::tick::State;
use crate::model::{Structure, StructureEntity};

/// Keeps the random source of the new UUIDs apart from the others.
const COPY: u64 = 0x57E;

/// The block that an entity is in.
fn block_of(placed: &SavedPlaced) -> Pos {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    let floor = placed.position.map(|v| v.floor() as i32);
    placed.hangs().map_or(floor, |(block, _)| block)
}

/// A point of a structure, from its corner, flipped and then turned with the blocks.
fn turned_point([x, y, z]: [f64; 3], how: &Stamp) -> [f64; 3] {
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
fn turned_yaw(yaw: f32, how: &Stamp) -> f32 {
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
fn turned_face(face: u8, how: &Stamp) -> u8 {
    let to = how.mirror.apply(how.rotation.apply(normal(face)));
    (0..6).find(|&f| normal(f) == to).unwrap_or(face)
}

impl State {
    /// The entities in the box of `size` at `origin`.
    pub(super) fn entities_of(
        &self,
        world: &str,
        origin: Pos,
        size: [i32; 3],
    ) -> Vec<StructureEntity> {
        let (Some(format), Some(chunks)) = (self.container_format(world), self.chunks.get(world))
        else {
            return Vec::new();
        };
        let end = [0, 1, 2].map(|i| origin[i] + size[i] - 1);
        // A wide painting is kept in the chunk of its middle, which can be the next one.
        let (low, high) = (
            ChunkPos::of_block(origin[0] - 1, origin[2] - 1),
            ChunkPos::of_block(end[0] + 1, end[2] + 1),
        );
        let columns = (low.x..=high.x).flat_map(|x| (low.z..=high.z).map(move |z| (x, z)));
        columns
            .filter_map(|(x, z)| chunks.full(ChunkPos { x, z }))
            .flat_map(|chunk| chunk.placed.clone().unwrap_or_default())
            .filter_map(|mut placed| {
                let at = block_of(&placed);
                let block = [0, 1, 2].map(|i| at[i] - origin[i]);
                if (0..3).any(|i| !(0..size[i]).contains(&block[i])) {
                    return None;
                }
                placed.position = [0, 1, 2].map(|i| placed.position[i] - f64::from(origin[i]));
                let nbt = format.write_entity(&placed)?;
                Some(StructureEntity { block, nbt })
            })
            .collect()
    }

    /// Places the entities of `structure` as new ones, flipped and turned like its blocks.
    pub(super) fn stamp_entities(
        &mut self,
        world: &str,
        origin: Pos,
        structure: &Structure,
        how: &Stamp,
    ) {
        let (Some(format), Some((seed, now))) = (
            self.container_format(world),
            self.chunks
                .get(world)
                .map(|c| (c.seed(), c.now().cast_unsigned())),
        ) else {
            return;
        };
        for (index, entity) in (0..).zip(&structure.entities) {
            let Some(mut placed) = format.read_entity(&entity.nbt) else {
                continue;
            };
            // Two loads in one tick, or after a restart, must not give one UUID twice.
            self.blocks.copied_entities += 1;
            let copy = self.blocks.copied_entities;
            let mut random = TickRandom::new(&[seed.cast_unsigned(), COPY, now, copy, index]);
            placed.uuid = Uuid::from_u64_pair(random.next_u64(), random.next_u64()).into_bytes();
            let turned = how.rotation.apply(how.mirror.apply(entity.block));
            let block = [0, 1, 2].map(|i| origin[i] + turned[i]);
            self.put_entity(world, origin, block, placed, how);
        }
    }

    /// Moves `placed`, as read from a structure, to its place and adds it.
    fn put_entity(
        &mut self,
        world: &str,
        origin: Pos,
        block: Pos,
        mut placed: SavedPlaced,
        how: &Stamp,
    ) {
        let size = self.entity_size(&placed.body);
        match &mut placed.body {
            PlacedBody::Stand(_) => {
                let at = turned_point(placed.position, how);
                placed.position = [0, 1, 2].map(|i| at[i] + f64::from(origin[i]));
                placed.rotation[0] = turned_yaw(placed.rotation[0], how);
            }
            PlacedBody::Frame(frame) => {
                frame.block = block;
                frame.facing = turned_face(frame.facing, how);
            }
            PlacedBody::Painting {
                block: at, facing, ..
            } => {
                *at = block;
                *facing = turned_face(*facing, how);
            }
        }
        if let Some((block, face)) = placed.hangs() {
            placed.position = hanging_middle(block, face, size);
            placed.rotation = hanging_rotation(face);
        }
        // What the entity was loaded with says where it was.
        let Some(format) = self.container_format(world) else {
            return;
        };
        let Some(nbt) = format.write_entity(&placed) else {
            return;
        };
        placed.nbt = nbt;
        // An entity whose chunk is not loaded is left out, as its blocks wait for it.
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.add_placed(placed);
        }
    }

    /// The blocks that a hanging entity spans, wide and high.
    fn entity_size(&self, body: &PlacedBody) -> [u8; 2] {
        let PlacedBody::Painting { variant, .. } = body else {
            return [1, 1];
        };
        let kinds = &self.player_settings.items.paintings;
        let kind = kinds.iter().find(|k| *k.name == *variant.as_str());
        kind.map_or([1, 1], |k| [k.width, k.height])
    }
}
