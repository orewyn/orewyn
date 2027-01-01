//! Where a load puts the entities of a structure.

use orewyn_shared::world::Vec3;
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

/// A new random UUID of an entity of `world`. The world is part of it: two worlds with one
/// seed and one clock draw the same numbers.
fn new_uuid(world: &str, random: &mut TickRandom) -> [u8; 16] {
    let world = crate::model::hash_bytes(world.as_bytes());
    Uuid::from_u64_pair(world ^ random.next_u64(), random.next_u64()).into_bytes()
}

/// Whether it, and what rides it, is somewhere and goes somewhere.
fn finite(thing: &mut StructureThing) -> bool {
    let all = |at: Vec3| <[f64; 3]>::from(at).iter().all(|v| v.is_finite());
    match thing {
        StructureThing::Cart(e) => all(e.position) && all(e.motion),
        StructureThing::Boat(e) => all(e.position) && all(e.motion),
        StructureThing::Fall(e) => all(e.position) && all(e.motion),
        StructureThing::Placed(e) => all(e.position),
        StructureThing::Entity(entity) => {
            let mut finite = true;
            each_rider(entity, &mut |e| {
                finite &= all(e.position) && all(e.motion);
                finite &= e.rotation.yaw.is_finite() && e.rotation.pitch.is_finite();
            });
            finite
        }
    }
}

/// The most blocks a tick that a loaded entity moves along an axis.
const FASTEST: f64 = 10.0;

/// Stops it along each axis that is faster than that, as vanilla does when it loads one: a
/// move of any length would be swept block by block.
fn slow(thing: &mut StructureThing) {
    let cap = |v: &mut Vec3| {
        let slowed = <[f64; 3]>::from(*v).map(|a| if a.abs() > FASTEST { 0.0 } else { a });
        *v = slowed.into();
    };
    match thing {
        StructureThing::Cart(e) => cap(&mut e.motion),
        StructureThing::Boat(e) => cap(&mut e.motion),
        StructureThing::Fall(e) => cap(&mut e.motion),
        StructureThing::Placed(_) => {}
        StructureThing::Entity(entity) => each_rider(entity, &mut |e| cap(&mut e.motion)),
    }
}

impl State {
    /// Places the entities of `structure` as new ones, flipped and turned like its blocks.
    /// One whose chunk is not loaded is left out, as its blocks wait for it.
    pub(crate) fn stamp_entities(
        &mut self,
        world: &str,
        origin: Pos,
        entities: &[StructureEntity],
        how: &Stamp,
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
            // Two loads in one tick, or after a restart, must not give one UUID twice.
            let copy = self.blocks.copied_entities.next(world);
            let mut random = TickRandom::new(&[seed, COPY, now, copy, index]);
            thing.moved(|p| {
                let at = turned_point(p, how);
                [0, 1, 2].map(|i| at[i] + f64::from(origin[i]))
            });
            // A file can hold anything.
            slow(&mut thing);
            if !finite(&mut thing) {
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
            let block = [0, 1, 2].map(|i| origin[i].saturating_add(turned[i]));
            match thing {
                StructureThing::Placed(mut placed) => {
                    placed.uuid = new_uuid(world, &mut random);
                    self.stamp_placed(world, block, placed, how);
                }
                StructureThing::Cart(mut cart) => {
                    cart.rotation.yaw = turned_yaw(cart.rotation.yaw, how);
                    let at = chunk_of(cart.position.x, cart.position.z);
                    if let Some(chunks) = self.chunks.get_mut(world) {
                        chunks.carts.add_saved(&cart);
                        chunks.touch(at);
                    }
                }
                StructureThing::Boat(mut boat) => {
                    boat.rotation.yaw = turned_yaw(boat.rotation.yaw, how);
                    let at = chunk_of(boat.position.x, boat.position.z);
                    if let Some(chunks) = self.chunks.get_mut(world) {
                        chunks.boats.add_saved(&boat);
                        chunks.touch(at);
                    }
                }
                StructureThing::Fall(fall) => {
                    let at = chunk_of(fall.position.x, fall.position.z);
                    if let Some(chunks) = self.chunks.get_mut(world) {
                        chunks.falls.open(&[fall]);
                        chunks.touch(at);
                    }
                }
                StructureThing::Entity(mut entity) => {
                    each_rider(&mut entity, &mut |e| {
                        e.uuid = new_uuid(world, &mut random);
                        e.rotation.yaw = turned_yaw(e.rotation.yaw, how);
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
        let at = chunk_of(entity.position.x, entity.position.z);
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
            PlacedBody::Stand(_) | PlacedBody::Crystal { .. } | PlacedBody::Cushion { .. } => {
                placed.rotation.yaw = turned_yaw(placed.rotation.yaw, how);
            }
            PlacedBody::Frame(frame) => {
                frame.block = block.into();
                frame.facing = turned_face(frame.facing, how);
            }
            PlacedBody::Painting {
                block: at, facing, ..
            } => {
                *at = block.into();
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
