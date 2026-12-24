//! Lightning: where it strikes in a thunderstorm, what a bolt does to blocks and to what
//! stands by it, and the skeleton traps that strikes bring ([ADR i0878](../../../../../docs/adr/i0878-the-kernel-runs-lightning.md)).
//!
//! `ponytail:` bolts and traps are not saved; upgrade path: the entity files of issue 191.

mod bolt;
mod hit;
mod strike;
mod trap;

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Keeps the draws and UUIDs of bolts apart from those of other things.
const SALT: u64 = 0xB017;

/// The bolts and the traps that wait.
#[derive(Debug, Default)]
pub(crate) struct Lightning {
    bolts: BTreeMap<EntityId, Bolt>,
    /// The age of each skeleton horse that is still a trap.
    traps: BTreeMap<EntityId, u32>,
    made: u64,
}

/// What vanilla's `LightningBolt` keeps.
#[derive(Debug)]
struct Bolt {
    life: i32,
    flashes: u32,
    /// Only seen and heard: it lights no fire and hurts nothing.
    visual_only: bool,
    /// What it already changed, so that a mob changes once.
    changed: BTreeSet<EntityId>,
    random: TickRandom,
}

impl State {
    /// Brings a bolt down at `at`.
    pub(crate) fn summon_lightning(&mut self, world: &str, at: [f64; 3], visual_only: bool) {
        let Some(kind) = EntityKind::by_name("lightning_bolt") else {
            return;
        };
        self.weather.lightning.made += 1;
        let made = self.weather.lightning.made;
        let hash = crate::model::hash_bytes(world.as_bytes()) ^ SALT;
        let entity = Entity::new(world.to_owned(), Uuid::from_u64_pair(hash, made), kind, at);
        let id = self.store.spawn();
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        let mut random = TickRandom::new(&[SALT, self.tick, made]);
        let bolt = Bolt {
            life: 2,
            flashes: random.next_below(3) + 1,
            visual_only,
            changed: BTreeSet::new(),
            random,
        };
        self.weather.lightning.bolts.insert(id, bolt);
    }

    /// Ticks every bolt and trap.
    pub(crate) fn tick_lightning(&mut self) {
        let bolts: Vec<EntityId> = self.weather.lightning.bolts.keys().copied().collect();
        for id in bolts {
            let Some(mut bolt) = self.weather.lightning.bolts.remove(&id) else {
                continue;
            };
            let Some(entity) = self.entities.all.get(&id) else {
                continue;
            };
            if !self.simulates(entity) {
                self.weather.lightning.bolts.insert(id, bolt);
                continue;
            }
            let (world, at) = (entity.world.clone(), entity.position);
            if self.tick_bolt(&world, at, &mut bolt) {
                self.weather.lightning.bolts.insert(id, bolt);
            } else {
                self.remove_entity(id);
            }
        }
        self.tick_traps();
    }
}
