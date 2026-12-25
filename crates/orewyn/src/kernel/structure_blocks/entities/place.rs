//! Where a load puts the entities of a structure.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{
    ChunkPos, PlacedBody, SavedEntity, SavedPlaced, hanging_middle, hanging_rotation,
};
use uuid::Uuid;

use super::shape::{turned_face, turned_point, turned_yaw};
use crate::kernel::chunks::{WorldChunks, chunk_of};
use crate::kernel::structure_blocks::Stamp;
use crate::kernel::tick::State;
use crate::kernel::worlds::EntityKey;
use crate::model::{StructureEntity, StructureThing, each_rider};

/// Keeps the random source of the new UUIDs apart from the others.
const COPY: u64 = 0x57E;

/// A new random UUID.
fn new_uuid(random: &mut TickRandom) -> [u8; 16] {
    Uuid::from_u64_pair(random.next_u64(), random.next_u64()).into_bytes()
}

/// Whether a cart or a block in the air is somewhere, and goes somewhere.
fn finite(thing: &StructureThing) -> bool {
    let motion = match thing {
        StructureThing::Cart(e) => e.motion,
        StructureThing::Fall(e) => e.motion,
        _ => [0.0; 3],
    };
    thing
        .position()
        .iter()
        .chain(&motion)
        .all(|v| v.is_finite())
}

/// Whether the entity, or one that rides it, is of a plugin other than `by`.
fn owned_by_another(thing: &mut StructureThing, by: &str) -> bool {
    let StructureThing::Entity(entity) = thing else {
        return false;
    };
    let mut found = false;
    each_rider(entity, &mut |e| {
        let owner = e.state.as_ref().and_then(|s| s.owner.as_ref());
        found |= owner.is_some_and(|o| o.plugin != by);
    });
    found
}

impl State {
    /// Places the entities of `structure` as new ones, flipped and turned like its blocks.
    /// One whose chunk is not loaded is left out, as its blocks wait for it.
    /// A plugin places those of its own, and those of no plugin.
    pub(in crate::kernel) fn stamp_entities(
        &mut self,
        world: &str,
        origin: Pos,
        entities: &[StructureEntity],
        how: &Stamp,
        plugin: Option<&str>,
    ) {
        let (Some(format), Some(chunks)) = (self.container_format(world), self.chunks.get(world))
        else {
            return;
        };
        let seed = chunks.seed().cast_unsigned();
        let now = chunks.now().cast_unsigned();
        let Some(blocks) = chunks.registry_arc() else {
            return;
        };
        for (index, entity) in (0..).zip(entities) {
            let Some(mut thing) = format.read_entity(&entity.nbt, &blocks) else {
                continue;
            };
            if plugin.is_some_and(|by| owned_by_another(&mut thing, by)) {
                continue;
            }
            // Two loads in one tick, or after a restart, must not give one UUID twice.
            self.blocks.copied_entities += 1;
            let copy = self.blocks.copied_entities;
            let mut random = TickRandom::new(&[seed, COPY, now, copy, index]);
            thing.moved(|p| {
                let at = turned_point(p, how);
                [0, 1, 2].map(|i| at[i] + f64::from(origin[i]))
            });
            // A file can hold anything, and only mobs are checked when they are added.
            if !finite(&thing) {
                continue;
            }
            let loaded = |c: &WorldChunks| {
                let [x, _, z] = thing.block();
                c.full(ChunkPos::of_block(x, z)).is_some()
            };
            // A hanging entity is in the block that it is turned to, not at its middle.
            if !matches!(thing, StructureThing::Placed(_))
                && !self.chunks.get(world).is_some_and(loaded)
            {
                continue;
            }
            let turned = how.rotation.apply(how.mirror.apply(entity.block));
            let block = [0, 1, 2].map(|i| origin[i] + turned[i]);
            match thing {
                StructureThing::Placed(mut placed) => {
                    placed.uuid = new_uuid(&mut random);
                    self.stamp_placed(world, block, placed, how);
                }
                StructureThing::Cart(mut cart) => {
                    cart.rotation[0] = turned_yaw(cart.rotation[0], how);
                    let at = chunk_of(cart.position[0], cart.position[2]);
                    if let Some(chunks) = self.chunks.get_mut(world) {
                        chunks.carts.add_saved(&cart);
                        chunks.touch(at);
                    }
                }
                StructureThing::Fall(fall) => {
                    let at = chunk_of(fall.position[0], fall.position[2]);
                    if let Some(chunks) = self.chunks.get_mut(world) {
                        chunks.falls.open(&[fall]);
                        chunks.touch(at);
                    }
                }
                StructureThing::Entity(mut entity) => {
                    each_rider(&mut entity, &mut |e| {
                        e.uuid = new_uuid(&mut random);
                        e.rotation[0] = turned_yaw(e.rotation[0], how);
                    });
                    self.stamp_saved(world, *entity, &mut random);
                }
            }
        }
    }

    /// Adds a mob, a loose entity or one of a plugin, with its riders.
    fn stamp_saved(&mut self, world: &str, mut entity: SavedEntity, random: &mut TickRandom) {
        each_rider(&mut entity, &mut |e| {
            if let Some(owner) = e.state.as_mut().and_then(|s| s.owner.as_mut()) {
                owner.number = self.copy_number(world, &owner.plugin, random);
            }
        });
        let at = chunk_of(entity.position[0], entity.position[2]);
        if let Err(Some(kept)) = self.revive_entity(world, None, entity)
            && let Some(chunks) = self.chunks.get_mut(world)
        {
            chunks.add_dormant(at, *kept);
        }
    }

    /// A number for a copy of a plugin's entity. The one that was saved, or another copy,
    /// can be in a chunk that is not loaded, where nothing counts its number, so a copy
    /// draws one from the upper half, far from those that a plugin counts up from.
    fn copy_number(&self, world: &str, plugin: &str, random: &mut TickRandom) -> u32 {
        let mut key = EntityKey {
            plugin: plugin.to_owned(),
            world: world.to_owned(),
            number: 0,
        };
        loop {
            #[allow(clippy::cast_possible_truncation, reason = "any of the low bits")]
            let drawn = random.next_u64() as u32;
            key.number = drawn | 1 << 31;
            if !self.worlds.number_taken(&key) {
                return key.number;
            }
        }
    }

    /// Hangs or stands `placed`, already moved, in the block that it is turned to.
    fn stamp_placed(&mut self, world: &str, block: Pos, mut placed: SavedPlaced, how: &Stamp) {
        let size = self.hanging_size(&placed);
        match &mut placed.body {
            PlacedBody::Stand(_) => {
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
        let (Some(format), Some(chunks)) = (self.container_format(world), self.chunks.get(world))
        else {
            return;
        };
        let Some(blocks) = chunks.registry_arc() else {
            return;
        };
        let thing = StructureThing::Placed(placed.clone());
        let Some(nbt) = format.write_entity(&thing, &blocks) else {
            return;
        };
        placed.nbt = nbt;
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.add_placed(placed);
        }
    }
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::{SavedOwner, SavedState};

    use super::*;

    fn of(plugin: &str) -> SavedEntity {
        let owner = SavedOwner {
            plugin: plugin.to_owned(),
            ..SavedOwner::default()
        };
        let state = SavedState {
            owner: Some(owner),
            ..SavedState::default()
        };
        SavedEntity {
            state: Some(Box::new(state)),
            ..SavedEntity::default()
        }
    }

    #[test]
    fn a_plugin_does_not_place_an_entity_that_is_or_carries_one_of_another() {
        let owned = |entity| owned_by_another(&mut StructureThing::Entity(Box::new(entity)), "a:b");
        assert!(!owned(of("a:b")));
        assert!(!owned(SavedEntity::default()));
        assert!(owned(of("c:d")));
        let mut ridden = of("a:b");
        ridden.passengers.push(of("c:d"));
        assert!(owned(ridden));
    }
}
