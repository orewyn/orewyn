//! What a plugin does to mobs from a hook: it spawns and counts them as a spawner does
//! ([ADR-2573](../../../../docs/adr/ADR-2573-plugins-spawn-natural-mobs-from-block-hooks.md)),
//! and puts a chest on one as a dispenser does
//! ([ADR-4094](../../../../docs/adr/ADR-4094-a-block-hook-puts-a-chest-on-a-mob.md)).
//!
//! The entities of the instance move into the call with the chunks, so that a call is
//! answered at once. The new mobs and chests appear when the call is over.

use std::mem;

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::packed;
use orewyn_shared::world::physics::Aabb;

use super::level::Level;
use crate::kernel::entities::table::Tables;
use crate::kernel::entities::{living_size, mobs_at, takes_chest};
use crate::kernel::spawners::{Surroundings, count_in, may_appear};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The most mobs that one call spawns.
const MOST: usize = 256;

/// What a spawn of a plugin asks for.
pub struct NaturalSpawn {
    /// The type, without `minecraft:`.
    pub kind: String,
    /// Where its feet are.
    pub feet: [f64; 3],
    /// The way that it looks, in degrees.
    pub yaw: f32,
    /// Its entity NBT, as a network NBT compound.
    pub nbt: Option<Vec<u8>>,
    /// The block light and then the sky light that it needs, in place of the light rules of
    /// its type.
    pub light: Option<[(u8, u8); 2]>,
}

/// What a call is lent to spawn and count with.
pub(crate) struct Wild {
    around: Surroundings,
    entities: Tables,
    spawns: Vec<NaturalSpawn>,
    chests: Vec<EntityId>,
}

impl State {
    pub(super) fn lend_wild(&mut self, world: &str) -> Wild {
        Wild {
            around: self.spawn_surroundings(world),
            entities: mem::take(&mut self.entities.all),
            spawns: Vec::new(),
            chests: Vec::new(),
        }
    }

    /// Takes the entities back, and lets the chests and the mobs of the call appear.
    pub(super) fn take_back_wild(&mut self, wild: Wild) {
        self.entities.all = wild.entities;
        let world = wild.around.world;
        for mob in wild.chests {
            self.add_chest(mob);
        }
        for spawn in wild.spawns {
            let kind = &spawn.kind;
            let Some(id) = self.egg_mob(&world, kind, spawn.feet, spawn.yaw) else {
                continue;
            };
            if let Some(nbt) = spawn.nbt {
                self.wear(id, kind, nbt);
            }
        }
    }
}

impl Level {
    /// Spawns a mob of the instance, as a spawner does, if it may appear there. Answers
    /// whether it appears, which it does when the call is over.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a type that is no mob, or more than 256 mobs in one call.
    pub fn spawn_natural(&mut self, world: Handle, spawn: NaturalSpawn) -> Result<bool, String> {
        self.check(world)?;
        if !self.stock.writes {
            return Err("a question of a station spawns nothing".to_owned());
        }
        let Some((width, height, _)) = living_size(&spawn.kind) else {
            return Err(format!("`{}` is not a mob", spawn.kind));
        };
        if self.stock.wild.spawns.len() >= MOST {
            return Err(format!("at most {MOST} mobs in one call"));
        }
        let Wild {
            around,
            entities,
            spawns,
            ..
        } = &mut self.stock.wild;
        let (kind, feet) = (&spawn.kind, spawn.feet);
        if !may_appear(&self.chunks, around, entities, kind, feet, spawn.light) {
            return Ok(false);
        }
        // In the way of the next one.
        let body = Aabb::of_entity(feet.into(), width.into(), height.into());
        around.bodies.get_or_insert_default().push(body);
        spawns.push(spawn);
        Ok(true)
    }

    /// Puts a chest on the first mob in the block at `at` that takes one and has none, which
    /// it gets when the call is over. Answers whether one takes it.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a question of a station.
    pub fn chest_mob(&mut self, world: Handle, at: u64) -> Result<bool, String> {
        self.check(world)?;
        if !self.stock.writes {
            return Err("a question of a station changes no mob".to_owned());
        }
        let mobs = self.chunks.providers.mobs.as_deref();
        let format = self.chunks.live.items.as_ref();
        let format = format.and_then(|items| items.format.as_deref());
        let Wild {
            around,
            entities,
            chests,
            ..
        } = &mut self.stock.wild;
        let pos = packed::block_at(at).into();
        let found = mobs_at(entities, &around.world, pos)
            .into_iter()
            .find(|id| {
                let e = entities.get(id);
                !chests.contains(id) && e.is_some_and(|e| takes_chest(e, mobs, format))
            });
        chests.extend(found);
        Ok(found.is_some())
    }

    /// The entities of type `kind` whose box reaches into the box from `min` to `max`, those
    /// that the call spawned included.
    ///
    /// # Errors
    ///
    /// Another world than the call's.
    pub fn count_entities(
        &mut self,
        world: Handle,
        kind: &str,
        min: [f64; 3],
        max: [f64; 3],
    ) -> Result<u32, String> {
        self.check(world)?;
        let area = Aabb {
            min: min.into(),
            max: max.into(),
        };
        let wild = &self.stock.wild;
        let size = living_size(kind);
        let new = wild.spawns.iter().filter(|s| {
            let (width, height, _) = size.unwrap_or_default();
            s.kind == kind
                && area.intersects(&Aabb::of_entity(s.feet.into(), width.into(), height.into()))
        });
        let new = new.count();
        let there = count_in(
            &self.chunks,
            &wild.entities,
            &wild.around.world,
            kind,
            &area,
        );
        let total = usize::try_from(there).unwrap_or_default() + new;
        Ok(u32::try_from(total).unwrap_or(u32::MAX))
    }
}
