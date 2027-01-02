//! What `benches/split.rs` measures: the entities of many worlds, split by world and put back.
//! test surface: the benchmark, which the crate's public API is the only way to reach

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::mobs::{MobAction, MobMind, MobSenses, MobWorld};
use uuid::Uuid;

use super::{Part, Split};
use crate::kernel::entities::{Entities, Entity};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;

#[derive(Debug)]
struct Idle;

impl MobMind for Idle {
    fn tick(&mut self, _: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        MobAction::facing(0.0)
    }
}

/// Worlds full of mobs, each with its mind.
#[derive(Debug)]
pub struct MobWorlds {
    entities: Entities,
    worlds: Vec<String>,
}

impl MobWorlds {
    /// `worlds` worlds of `mobs` zombies each.
    #[must_use]
    pub fn new(worlds: u32, mobs: u32) -> Self {
        let mut entities = Entities::default();
        let kind = EntityKind::by_name("zombie").unwrap_or(EntityKind(u16::MAX));
        let names: Vec<String> = (0..worlds).map(|w| format!("world{w}")).collect();
        for (world, first) in names.iter().zip((0..).step_by(mobs as usize)) {
            for id in (first..).take(mobs as usize) {
                let uuid = Uuid::from_u128(u128::from(id));
                let entity = Entity::new(world.clone(), uuid, kind, [0.0; 3]);
                entities.add(EntityId(id), entity);
                if let Some(mut minds) = entities.all.minds_of(world) {
                    minds.insert(EntityId(id), Box::new(Idle));
                }
            }
        }
        Self {
            entities,
            worlds: names,
        }
    }

    /// Splits off a part for each world and puts all of them back.
    pub fn split_and_join(&mut self) {
        let of = self.worlds.len() as u64;
        let members = BTreeMap::new();
        let mut parts = Vec::with_capacity(self.worlds.len());
        for (index, world) in (0..).zip(&self.worlds) {
            let mut part = Part::new(BTreeSet::from([world.clone()]), &members, index, of);
            part.entities = self.entities.all.split(&part);
            let mut entities = self.entities.split(&part);
            entities.all = std::mem::take(&mut part.entities);
            parts.push(entities);
        }
        for part in parts {
            self.entities.join(part);
        }
    }
}
