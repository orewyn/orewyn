//! The minds of the vanilla mobs: each tick, what they choose becomes the drive that
//! `vanilla:physics` moves them by, before [`super::living`] does
//! ([ADR 0670](../../../../../docs/adr/0670-the-vanilla-mobs-are-a-native-module.md)).
//!
//! `ponytail:` on the tick thread, as the movement of living entities is, with the mind of a
//! mob kept in memory only. Upgrade path: a system for each region on the pool.

use crate::kernel::entities::Role;
use std::collections::BTreeMap;

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::mobs::{MobAction, MobPeer, MobSenses, MobWorld};
use orewyn_shared::world::paths::{FoundPath, PathQuery};

use super::grazing;
use crate::kernel::combat::Difficulty;
use crate::kernel::path::{PathType, PathWorld, Scratch, query};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;

mod act;
mod fuse;
mod threats;

/// The metadata index of a creeper that was lit.
pub(crate) const IGNITED: u8 = 18;

/// The nodes that the mobs of one world visit in one tick, as the paths of plugins do.
const NODES_PER_TICK: u64 = 5_000;

/// The blocks and paths of one world, for one tick.
struct Ground<'a> {
    blocks: &'a dyn PathWorld,
    grazeable: &'a dyn Fn([i32; 3]) -> bool,
    scratch: &'a mut Scratch,
    visited: u64,
}

impl MobWorld for Ground<'_> {
    fn find_path(&mut self, wanted: &PathQuery) -> Option<FoundPath> {
        if self.visited >= NODES_PER_TICK {
            return None;
        }
        let (path, visited) = query::search(self.blocks, wanted, self.scratch);
        self.visited += u64::from(visited);
        path
    }

    fn solid(&self, [x, y, z]: [i32; 3]) -> bool {
        self.blocks.block(BlockPos { x, y, z }).solid
    }

    fn water(&self, [x, y, z]: [i32; 3]) -> bool {
        self.blocks.block(BlockPos { x, y, z }).water
    }

    fn wooden_door(&self, [x, y, z]: [i32; 3]) -> bool {
        self.blocks.block(BlockPos { x, y, z }).kind == PathType::DoorWoodClosed
    }

    fn grazeable(&self, block: [i32; 3]) -> bool {
        (self.grazeable)(block)
    }
}

impl State {
    /// Lets the mobs that a player keeps active choose, in the order of their IDs.
    pub(crate) fn tick_native_mobs(&mut self) {
        let worlds: Vec<String> = self
            .chunks
            .iter()
            .filter(|(_, c)| c.providers.mobs.is_some())
            .map(|(world, _)| world.clone())
            .collect();
        for world in worlds {
            let ids = self.minded(&world);
            if !ids.is_empty() {
                self.tick_minds(&world, &ids);
            }
        }
    }

    /// The mobs of a world that act in this tick; makes the mind of one that has none.
    fn minded(&mut self, world: &str) -> Vec<EntityId> {
        let Some(mobs) = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.mobs.clone())
        else {
            return Vec::new();
        };
        let walkers = self.entities.all.with(Role::Living);
        let active: Vec<(EntityId, &str, u64)> = walkers
            .into_iter()
            .filter_map(|id| Some((id, self.entities.all.get(&id)?)))
            .filter(|(_, e)| e.world == world && e.owner.is_none())
            .filter(|(_, e)| !e.steered && !e.wounds.is_dying())
            .filter(|(_, e)| e.vehicle.is_none() && self.simulates(e))
            .filter_map(|(id, e)| Some((id, e.kind.info()?.name, e.uuid.as_u64_pair().1)))
            .collect();
        // Only the tick thread reads them; the lock makes the state shareable.
        let Ok(minds) = self.entities.minds.get_mut() else {
            return Vec::new();
        };
        active
            .into_iter()
            .filter(|&(id, kind, seed)| {
                if let std::collections::btree_map::Entry::Vacant(new) = minds.entry(id)
                    && let Some(mind) = mobs.mind(kind, seed)
                {
                    new.insert(mind);
                }
                minds.contains_key(&id)
            })
            .map(|(id, ..)| id)
            .collect()
    }

    /// The mobs of `ids` by kind, as the others of a kind see them.
    fn peers_of(&self, ids: &[EntityId]) -> BTreeMap<&'static str, Vec<MobPeer>> {
        let mut peers: BTreeMap<&str, Vec<MobPeer>> = BTreeMap::new();
        for e in ids.iter().filter_map(|id| self.entities.all.get(id)) {
            if let Some(kind) = e.kind.info() {
                peers.entry(kind.name).or_default().push(MobPeer {
                    id: e.uuid.as_u128(),
                    feet: e.position,
                    baby: e.life.is_baby(),
                    in_love: e.life.love > 0,
                });
            }
        }
        peers
    }

    fn tick_minds(&mut self, world: &str, ids: &[EntityId]) {
        let forage = self.foraging(world, ids);
        let players = self.noticed(world);
        let physics = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.physics.clone());
        let peers = self.peers_of(ids);
        let owners = self.owners_in_sight(ids, &players);
        let threats = self.threats(ids);
        let undead = self.undead(world);
        let feared = self.cats(world);
        let held: BTreeMap<EntityId, [f64; 3]> = ids
            .iter()
            .filter_map(|&id| {
                let e = self.entities.all.get(&id)?;
                Some((id, self.holder_feet(e.leash?, world)?))
            })
            .collect();
        let targets = self.targets_in_sight(ids, &players);
        let seen = self.seen_by_swellers(ids);
        let hard = self.difficulty_of(world) == Difficulty::Hard;
        let (entities, worlds) = (&self.entities.all, &self.worlds);
        let (chunks, tags) = (self.chunks.get(world), &self.commands.block_tags);
        let grazeable = |block| chunks.is_some_and(|c| grazing::food(c, tags, block).is_some());
        let Ok(minds) = self.entities.minds.get_mut() else {
            return;
        };
        let actions = worlds.with_path_world(world, physics.as_deref(), |blocks| {
            let mut scratch = Scratch::default();
            let mut ground = Ground {
                blocks,
                grazeable: &grazeable,
                scratch: &mut scratch,
                visited: 0,
            };
            let mut actions: Vec<(EntityId, MobAction)> = Vec::with_capacity(ids.len());
            for &id in ids {
                let (Some(e), Some(mind)) = (entities.get(&id), minds.get_mut(&id)) else {
                    continue;
                };
                let Some(body) = &e.living else { continue };
                let senses = MobSenses {
                    feet: e.position,
                    yaw: e.rotation[0],
                    size: [body.build.width, body.build.heights[0], body.build.eyes[0]],
                    on_ground: e.on_ground,
                    players: &players,
                    id: e.uuid.as_u128(),
                    baby: e.life.is_baby(),
                    in_love: e.life.love > 0,
                    peers: e
                        .kind
                        .info()
                        .and_then(|k| peers.get(k.name))
                        .map_or(&[], Vec::as_slice),
                    leash: held.get(&id).copied(),
                    hurt: e.wounds.panics(),
                    attacked: e.wounds.was_attacked(),
                    curled: e.is_curled(),
                    undead: &undead,
                    sitting: e.tame.is_some_and(|t| t.sitting),
                    owner: owners.get(&id).copied(),
                    threat: threats.get(&id).copied(),
                    target: targets.get(&id).copied(),
                    sees_target: seen.contains(&id),
                    ignited: e.metadata.contains(&(IGNITED, MetadataValue::Bool(true))),
                    feared: &feared,
                    forage: forage.get(&id).copied(),
                    breaks_doors: hard && e.breaks_doors,
                };
                actions.push((id, mind.tick(senses, &mut ground)));
            }
            actions
        });
        for (id, action) in actions.unwrap_or_default() {
            self.act(id, action);
        }
    }
}
