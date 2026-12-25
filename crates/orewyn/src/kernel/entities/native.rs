//! The minds of the vanilla mobs: each tick, what they choose becomes the drive that
//! `vanilla:physics` moves them by, before [`super::living`] does
//! ([ADR 0670](../../../../../docs/adr/0670-the-vanilla-mobs-are-a-native-module.md)).
//!
//! `ponytail:` on the tick thread, as the movement of living entities is, with the mind of a
//! mob kept in memory only. Upgrade path: a system for each region on the pool.

use std::collections::BTreeMap;

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::mobs::{MobAction, MobPeer, MobPlayer, MobSenses, MobWorld};
use orewyn_shared::world::paths::{FoundPath, PathQuery};

use super::grazing;
use crate::kernel::path::{PathWorld, Scratch, query};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand};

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
        let active: Vec<(EntityId, &str, u64)> = self
            .entities
            .all
            .iter()
            .filter(|(_, e)| e.world == world && e.living.is_some() && e.owner.is_none())
            .filter(|(_, e)| !e.steered && !e.wounds.is_dying())
            .filter(|(_, e)| e.vehicle.is_none() && self.simulates(e))
            .filter_map(|(&id, e)| Some((id, e.kind.info()?.name, e.uuid.as_u64_pair().1)))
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

    /// The players of a world whom mobs notice.
    fn noticed(&self, world: &str) -> Vec<MobPlayer> {
        let mut players = Vec::new();
        for (&uuid, &entity) in &self.players {
            let mode = self.worlds.client_of(entity).map(|c| c.mode);
            if self.members.get(&entity).is_none_or(|w| w != world)
                || mode == Some(GameMode::Spectator)
                || self.deaths.is_gone(entity, self.tick)
            {
                continue;
            }
            let Some(at) = self.parts.positions.get(&entity) else {
                continue;
            };
            let held = |hand| self.in_hand(entity, hand).map(|(_, item)| item);
            players.push(MobPlayer {
                id: uuid.as_u128(),
                feet: at.block(),
                eye_y: at.y + 1.62,
                held: [held(Hand::Main), held(Hand::Off)],
            });
        }
        players.sort_by_key(|p| p.id);
        players
    }

    /// The feet of the owner of each tamed mob whose owner is noticed.
    fn owners_in_sight(
        &self,
        ids: &[EntityId],
        players: &[MobPlayer],
    ) -> BTreeMap<EntityId, [f64; 3]> {
        ids.iter()
            .filter_map(|&id| {
                let owner = u128::from_be_bytes(self.entities.all.get(&id)?.tame?.owner);
                let player = players.iter().find(|p| p.id == owner)?;
                Some((id, player.feet))
            })
            .collect()
    }

    fn tick_minds(&mut self, world: &str, ids: &[EntityId]) {
        let players = self.noticed(world);
        let physics = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.physics.clone());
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
        let owners = self.owners_in_sight(ids, &players);
        let held: BTreeMap<EntityId, [f64; 3]> = ids
            .iter()
            .filter_map(|&id| {
                let e = self.entities.all.get(&id)?;
                Some((id, self.holder_feet(e.leash?, world)?))
            })
            .collect();
        let uuids: BTreeMap<EntityId, u128> = self
            .players
            .iter()
            .map(|(uuid, &entity)| (entity, uuid.as_u128()))
            .collect();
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
                    sitting: e.tame.is_some_and(|t| t.sitting),
                    owner: owners.get(&id).copied(),
                    target: e.anger.and_then(|a| {
                        let uuid = uuids.get(&a.at)?;
                        players.iter().find(|p| p.id == *uuid).map(|p| p.feet)
                    }),
                };
                actions.push((id, mind.tick(senses, &mut ground)));
            }
            actions
        });
        for (id, action) in actions.unwrap_or_default() {
            self.act(id, action);
        }
    }

    /// Does what the mind of `id` chose in this tick.
    fn act(&mut self, id: EntityId, action: MobAction) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        if let Some(to) = action.teleport {
            (e.position, e.velocity) = (to, [0.0; 3]);
        }
        e.rotation = [action.yaw, action.head[1]];
        e.head = Some(action.head[0]);
        if let Some(body) = &mut e.living {
            body.drive = Some(action.drive);
            body.flight = action.flight;
        }
        if let Some(mate) = action.mate {
            self.breed(id, mate);
        }
        if let Some(step) = action.graze {
            self.graze(id, step);
        }
        if action.lays {
            self.lay_egg(id);
        }
        if action.bites {
            self.mob_bite(id);
        }
    }
}
