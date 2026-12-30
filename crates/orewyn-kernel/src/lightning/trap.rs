//! The skeleton trap: a horse that a strike left behind springs when a player comes close, into
//! four skeletons on four horses, as vanilla does.
//!
//! `ponytail:` the helmets and bows of the skeletons are never enchanted, and the riders
//! stay mounted only until something moves them. Upgrade path: the difficulty's gear
//! (issue 1325) and goals.

use uuid::Uuid;

use super::Cause;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::living_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_shared::world::spawning::{Looks, NewMob};

/// How near a player springs the trap.
const NEAR: f64 = 10.0;
/// The ticks after which a trap that nobody came to is gone.
const LIFE: u32 = 18_000;
/// The horses and skeletons that come besides the trap's own.
const COMPANY: usize = 3;

impl State {
    /// Adds a mob that the spawn cycle neither counts nor removes.
    pub(crate) fn add_lasting(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
    ) -> Option<EntityId> {
        self.add_made(world, kind, position, yaw, None)
    }

    /// [`Self::add_lasting`] with `looks`, instead of those of a new mob.
    pub(crate) fn add_made(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
        looks: Option<Looks>,
    ) -> Option<EntityId> {
        let (width, height, _) = living_size(kind)?;
        let mob = NewMob {
            kind: kind.to_owned(),
            position: position.into(),
            yaw,
            width: width.into(),
            height: height.into(),
            rule: None,
            looks,
        };
        let seed = self.chunks.get(world).map_or(0, WorldChunks::seed);
        let id = self.add_natural(world, seed.cast_unsigned(), &mob, None)?;
        self.entities.all.get_mut(&id)?.natural = None;
        Some(id)
    }

    /// Leaves a skeleton horse that waits for a player.
    pub(crate) fn set_trap(&mut self, world: &str, at: [f64; 3]) -> Option<EntityId> {
        let horse = self.add_lasting(world, "skeleton_horse", at, 0.0)?;
        self.weather.lightning.traps.insert(horse, 0);
        Some(horse)
    }

    pub(super) fn tick_traps(&mut self) {
        let traps: Vec<EntityId> = self.weather.lightning.traps.keys().copied().collect();
        for horse in traps {
            let Some(entity) = self.entities.all.get(&horse) else {
                self.weather.lightning.traps.remove(&horse);
                continue;
            };
            if !self.simulates(entity) {
                continue;
            }
            let (world, at) = (entity.world().clone(), entity.position);
            if self.player_within(&world, at) {
                self.weather.lightning.traps.remove(&horse);
                self.spring(&world, at, horse);
            } else if let Some(age) = self.weather.lightning.traps.get_mut(&horse) {
                *age += 1;
                if *age >= LIFE {
                    self.weather.lightning.traps.remove(&horse);
                    self.remove_entity(horse);
                }
            }
        }
    }

    fn player_within(&self, world: &str, at: [f64; 3]) -> bool {
        self.players.values().any(|&p| {
            self.player_box(world, p).is_some()
                && self.activity.positions.get(&p).is_some_and(|there| {
                    let square: f64 = there
                        .block()
                        .iter()
                        .zip(at)
                        .map(|(a, b)| (a - b) * (a - b))
                        .sum();
                    square < NEAR * NEAR
                })
        })
    }

    fn spring(&mut self, world: &str, at: [f64; 3], horse: EntityId) {
        self.lightning_strikes(world, at, Cause::Spring);
        self.mount_skeleton(world, at, horse);
        for _ in 0..COMPANY {
            if let Some(horse) = self.add_lasting(world, "skeleton_horse", at, 0.0) {
                self.mount_skeleton(world, at, horse);
            }
        }
    }

    fn mount_skeleton(&mut self, world: &str, at: [f64; 3], horse: EntityId) {
        let Some(rider) = self.add_lasting(world, "skeleton", at, 0.0) else {
            return;
        };
        // What vanilla arms the riders with, before it enchants them by the difficulty.
        self.arm(rider, &["minecraft:iron_helmet", "minecraft:bow"]);
        let uuid = |id: EntityId| -> Option<Uuid> { self.entities.all.get(&id).map(|e| e.uuid) };
        if let (Some(rider), Some(horse)) = (uuid(rider), uuid(horse)) {
            self.entities.ride(rider, Some(horse));
        }
    }
}
