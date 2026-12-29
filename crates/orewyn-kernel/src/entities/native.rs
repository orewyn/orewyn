//! The minds of the vanilla mobs: each tick, what they choose becomes the drive that
//! `vanilla:physics` moves them by, before [`super::living`] does
//! ([ADR-0240](../../../../docs/adr/ADR-0240-the-vanilla-mobs-are-a-native-module.md)).
//!
//! The mobs of a world choose on the workers, all from the world as it stood; what they chose
//! is applied in the order of their IDs
//! ([ADR-0552](../../../../docs/adr/ADR-0552-mobs-compute-on-the-workers.md)).
//!
//! `ponytail:` the mind of a mob is kept in memory only.

use crate::kernel::entities::Entity;
use crate::kernel::entities::Role;
use crate::kernel::entities::clicked::Clicked;
use crate::model::MetadataValue;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::mobs::{MobAction, MobBatch, MobWorld, NativeMobs};
use orewyn_shared::world::paths::{FoundPath, PathQuery};
use orewyn_shared::world::physics::Physics;

use self::around::Around;
use super::grazing;
use crate::kernel::path::{PathType, PathWorld, Scratch, query};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod act;
mod around;
mod carried;
mod choose;
mod fuse;
mod looks;
mod music;
mod peers;
mod remote;
mod threats;

/// The metadata index of a creeper that was lit.
pub(crate) const IGNITED: u8 = 18;

impl Entity {
    /// Whether it is a creeper that was lit.
    fn ignited(&self) -> bool {
        self.metadata
            .contains(&(IGNITED, MetadataValue::Bool(true)))
    }
}

/// The nodes that one mob visits in one tick before it gets no more paths, as the paths of
/// a plugin do. For each mob, so that the answer does not depend on who searched before.
const NODES_PER_TICK: u64 = 5_000;

thread_local! {
    /// The buffers of the path searches of this thread.
    static SCRATCH: RefCell<Scratch> = RefCell::default();
}

/// The blocks and paths of one world, for one mob in one tick.
struct Ground<'a> {
    blocks: &'a dyn PathWorld,
    grazeable: &'a (dyn Fn([i32; 3]) -> bool + Sync),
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

/// The mobs of one world that act in a tick, and what they see of it.
struct Herd {
    world: String,
    ids: Vec<EntityId>,
    around: Around,
    physics: Option<Arc<dyn Physics>>,
    /// The minds, when a plugin has them.
    mobs: Option<Arc<dyn NativeMobs>>,
    /// The note blocks that played since the last tick.
    notes: Vec<[i32; 3]>,
}

impl State {
    /// Lets the mobs that a player keeps active choose: those of all worlds at once on the
    /// workers, from the worlds as they stand. Then each does what it chose, world by world
    /// in the order of their IDs.
    pub(crate) fn tick_native_mobs(&mut self) {
        // A click waits for one tick of the mind, and no longer.
        let clicks = std::mem::take(&mut self.entities.clicks);
        let mut notes = std::mem::take(&mut self.entities.notes);
        let (remote, herds): (Vec<Herd>, Vec<Herd>) = self
            .minded(&clicks)
            .into_iter()
            .map(|(world, ids)| Herd {
                around: self.around_mobs(&world, &ids, &clicks),
                physics: self
                    .chunks
                    .get(&world)
                    .and_then(|c| c.providers.physics.clone()),
                mobs: self
                    .chunks
                    .get(&world)
                    .and_then(|c| c.providers.mobs.clone()),
                notes: notes.remove(&world).unwrap_or_default(),
                world,
                ids,
            })
            .partition(|h| h.mobs.as_ref().is_some_and(|m| m.remote().is_some()));
        let mut chosen = self.think(&herds);
        chosen.extend(self.think_remote(&remote));
        for (id, action) in chosen {
            if let (Some(click), Some(answer)) = (clicks.get(&id), &action.answer) {
                self.answer_click(id, click, answer);
            }
            // Of the body, not of the AI: also one that rides or has `NoAI`.
            if let Some(names) = &action.turns_away {
                self.set_turns_away(id, names);
            }
            if let Some(throws) = &action.throws_back {
                self.set_throws_back(id, throws);
            }
            if self.entities.all.get(&id).is_some_and(|e| e.no_ai) {
                self.act_without_ai(id, &action);
            } else {
                self.act(id, action);
            }
        }
    }

    /// The mobs that act in this tick, by world; makes the mind of one that has none.
    /// One with `NoAI` asks its mind only about what vanilla runs outside its AI: a click and
    /// a lit fuse.
    fn minded(&mut self, clicks: &BTreeMap<EntityId, Clicked>) -> BTreeMap<String, Vec<EntityId>> {
        let walkers = self.entities.all.with(Role::Living);
        let active: Vec<(EntityId, &str, &str, u64, Option<bool>)> = walkers
            .into_iter()
            .filter_map(|id| Some((id, self.entities.all.get(&id)?)))
            .filter(|(_, e)| e.owner.is_none() && !e.steered && !e.wounds.is_dying())
            .filter(|(_, e)| self.simulates(e))
            .filter(|(id, e)| !e.no_ai || clicks.contains_key(id) || e.ignited())
            .filter_map(|(id, e)| {
                let seed = e.uuid.as_u64_pair().1;
                let seated = e.vehicle.map(|_| e.no_ai);
                Some((id, e.world().as_str(), e.kind.info()?.name, seed, seated))
            })
            .collect();
        let mut herds: BTreeMap<String, Vec<EntityId>> = BTreeMap::new();
        // Only the tick thread reads them; the lock makes the state shareable.
        let Ok(minds) = self.entities.minds.get_mut() else {
            return herds;
        };
        for (id, world, kind, seed, seated) in active {
            let providers = self.chunks.get(world).map(|c| &c.providers);
            let Some(mobs) = providers.and_then(|p| p.mobs.as_ref()) else {
                continue;
            };
            // Only a plugin's mind is asked about a mob that rides, and not one with `NoAI`.
            if seated.is_some_and(|no_ai| no_ai || mobs.remote().is_none()) {
                continue;
            }
            if mobs.remote().is_none()
                && let std::collections::btree_map::Entry::Vacant(new) = minds.entry(id)
                && let Some(mind) = mobs.mind(kind, seed)
            {
                new.insert(mind);
            }
            // A plugin's minds are its own; the host knows which types they are for.
            if minds.contains_key(&id) || (mobs.remote().is_some() && mobs.runs(kind)) {
                herds.entry(world.to_owned()).or_default().push(id);
            }
        }
        herds
    }

    /// What each mob of the herds chooses, in the order of the herds and then of the IDs.
    fn think(&mut self, herds: &[Herd]) -> Vec<(EntityId, MobAction)> {
        let mut herd_of: Vec<(EntityId, usize)> = (herds.iter().enumerate())
            .flat_map(|(n, herd)| herd.ids.iter().map(move |&id| (id, n)))
            .collect();
        herd_of.sort_unstable();
        // The vanilla minds sense what a plugin's mobs sense: the batch of `orewyn:mobs/api`.
        let batches: Vec<MobBatch> = herds.iter().map(|h| self.batch_of(h)).collect();
        let Ok(minds) = self.entities.minds.get_mut() else {
            return Vec::new();
        };
        let mut thinking: Vec<_> = minds
            .iter_mut()
            .filter_map(|(&id, mind)| {
                let at = herd_of.binary_search_by_key(&id, |&(id, _)| id).ok()?;
                Some((herd_of.get(at)?.1, id, mind))
            })
            .collect();
        thinking.sort_by_key(|&(herd, id, _)| (herd, id));
        let chunks = &self.chunks;
        let tags = &self.commands.block_tags;
        let (pool, pace) = (&self.pool, &mut self.entities.paces.minds);
        let worlds: Vec<(&str, Option<&dyn Physics>)> = herds
            .iter()
            .map(|h| (h.world.as_str(), h.physics.as_deref()))
            .collect();
        let chosen = self.worlds.with_path_worlds(&worlds, |grounds| {
            pool.map_paced(pace, &mut thinking, |(n, id, mind)| {
                let (herd, blocks) = (herds.get(*n)?, *grounds.get(*n)?);
                let batch = batches.get(*n)?;
                let at = batch.mobs.binary_search_by_key(&id.0, |m| m.number).ok()?;
                let senses = batch.senses(batch.mobs.get(at)?);
                let world = chunks.get(&herd.world);
                let grazeable =
                    |block| world.is_some_and(|c| grazing::food(c, tags, block).is_some());
                SCRATCH.with_borrow_mut(|scratch| {
                    let mut ground = Ground {
                        blocks,
                        grazeable: &grazeable,
                        scratch,
                        visited: 0,
                    };
                    Some((*id, mind.tick(senses, &mut ground)))
                })
            })
        });
        chosen.unwrap_or_default().into_iter().flatten().collect()
    }
}
