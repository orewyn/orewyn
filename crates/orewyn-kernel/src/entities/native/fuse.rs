//! What the fuse of a creeper does, as in vanilla 26.4.1.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::game_rules::{MOB_EXPLOSION_DROP_DECAY, MOB_GRIEFING};
use orewyn_shared::world::mobs::Fuse;

use super::around::NEAR;
use crate::kernel::entities::{Blaster, Entity, event_entity};
use crate::kernel::explosion::{Blast, ToBlocks};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MetadataValue, SoundCategory};

/// The metadata indices of the way that the fuse runs and of a charged creeper.
const SWELL_DIRECTION: u8 = 16;
const POWERED: u8 = 17;
/// The radius of the explosion, and how many times that of a charged one.
const RADIUS: f32 = 3.0;
const CHARGED: f32 = 2.0;

fn charged(e: &Entity) -> bool {
    e.metadata.contains(&(POWERED, MetadataValue::Bool(true)))
}

impl State {
    /// Those of `ids` that see whom they go for, and want to know it: a mob that explodes,
    /// and each mob of a plugin.
    pub(super) fn seen_by_swellers(&self, ids: &[EntityId]) -> BTreeSet<EntityId> {
        let sees = |&id: &EntityId| {
            let Some(e) = self.entities.all.get(&id) else {
                return false;
            };
            let mobs = self
                .chunks
                .get(e.world())
                .and_then(|c| c.providers.mobs.as_ref());
            let swells = mobs
                .zip(e.kind.info())
                .is_some_and(|(m, k)| m.swells(k.name));
            let range = self.monster_of(id).map(|m| m.follow_range);
            let chooses = self.chooses_targets(e.world());
            let range = range.or_else(|| chooses.then_some(NEAR));
            (swells || chooses)
                && e.anger
                    .zip(range)
                    .is_some_and(|(anger, range)| self.mob_sees(id, anger.at, range))
        };
        ids.iter().copied().filter(sees).collect()
    }

    /// The mob that explodes, as the deaths of its blast name it.
    pub(crate) fn blaster(&self, id: EntityId) -> Option<Arc<Blaster>> {
        let e = self.entities.all.get(&id)?;
        let (mob, charged) = (event_entity(e)?, charged(e));
        Some(Arc::new(Blaster { mob, charged }))
    }

    pub(super) fn fuse(&mut self, id: EntityId, fuse: Fuse) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let (world, center) = (e.world().clone(), e.position);
        match fuse {
            Fuse::Swells => {
                e.describe(vec![(SWELL_DIRECTION, MetadataValue::Int(1))]);
                let loud = (1.0, 0.5);
                let hostile = SoundCategory::Hostile;
                self.sound_near(&world, center, "entity.creeper.primed", hostile, loud);
            }
            Fuse::Shrinks => e.describe(vec![(SWELL_DIRECTION, MetadataValue::Int(-1))]),
            Fuse::Explodes => {
                let charged = charged(e);
                let rules = self.rules_of(&world);
                let blast = Blast {
                    center,
                    radius: if charged { RADIUS * CHARGED } else { RADIUS },
                    decay: rules.bool(MOB_EXPLOSION_DROP_DECAY),
                    owner: None,
                    mob: Some(id),
                    entity: None,
                    respawn_point: false,
                    spares_rails: false,
                    to_blocks: ToBlocks {
                        sets_fire: false,
                        keeps_blocks: !rules.bool(MOB_GRIEFING),
                        withers: false,
                    },
                };
                self.explode(&world, blast);
                self.remove_entity(id);
            }
        }
    }
}
