//! The mobs whose minds are a plugin's: each world's mobs choose in one call, with what each
//! senses.

use std::collections::BTreeSet;

use orewyn_shared::world::mobs::{MobAction, MobBatch, MobSense};

use super::Herd;
use super::around::{Around, NEAR};
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// What each mob of the herds chooses, asked world by world, in the order of the herds
    /// and then of the IDs.
    ///
    /// `ponytail:` the tick waits for the call. Upgrade path: the inbox of the plugin
    /// ([#1595](https://github.com/orewyn/orewyn/issues/1595)).
    pub(super) fn think_remote(&mut self, herds: &[Herd]) -> Vec<(EntityId, MobAction)> {
        let mut chosen = Vec::new();
        for herd in herds {
            let Some(mobs) = herd.mobs.as_deref().and_then(|m| m.remote()) else {
                continue;
            };
            let batch = self.batch_of(herd);
            let asked: BTreeSet<u64> = batch.mobs.iter().map(|m| m.number).collect();
            let mut answers = mobs.think(&herd.world, &batch);
            // Only mobs that were asked, each once, in the order of their IDs.
            answers.retain(|a| asked.contains(&a.number));
            answers.sort_by_key(|a| a.number);
            answers.dedup_by_key(|a| a.number);
            chosen.extend(answers.into_iter().map(|a| (EntityId(a.number), a.action)));
        }
        chosen
    }

    /// The mobs of a herd and what they sense, in the order of their IDs. What each sees of
    /// the world as it stands is found on the workers
    /// ([ADR-1655](../../../../../docs/adr/ADR-1655-mobs-sense-on-the-workers.md)).
    pub(super) fn batch_of(&mut self, herd: &Herd) -> MobBatch {
        let mut batch = herd.around.shared();
        let mut pace = std::mem::take(&mut self.entities.paces.sight);
        let mut seers: Vec<Seer<'_>> = (herd.ids.iter())
            .filter_map(|&id| self.seer(herd, id))
            .collect();
        let seen = (self.pool).map_paced(&mut pace, &mut seers, |s| s.look(&herd.around));
        batch.mobs = (seers.iter().zip(seen))
            .filter_map(|(seer, mob)| Some(self.sensed(herd, seer.id, mob?)))
            .collect();
        self.entities.paces.sight = pace;
        batch
    }

    /// What a worker needs to find what the mob `id` sees.
    fn seer<'a>(&'a self, herd: &'a Herd, id: EntityId) -> Option<Seer<'a>> {
        let entity = self.entities.all.get(&id)?;
        let range = self
            .monster_of(id)
            .map_or(NEAR, |m| m.follow_range.max(NEAR));
        let kind = entity.kind.info()?.name;
        let of_type = herd.mobs.as_deref().map_or(&[][..], |m| m.wants(kind));
        Some(Seer {
            id,
            entity,
            range,
            wanted: entity.wants_among(of_type),
        })
    }

    /// Adds to what the mob `id` sees what only the tick thread knows.
    fn sensed(&self, herd: &Herd, id: EntityId, mut mob: MobSense) -> MobSense {
        let ear = [mob.feet.x, mob.feet.y + f64::from(mob.size[2]), mob.feet.z];
        mob.note = self
            .heard_note(&herd.world, &herd.notes, ear)
            .map(Into::into);
        mob.jukebox = self.playing_near(&herd.world, ear).map(Into::into);
        mob.riders = (self.entities.riding.riders(id).iter())
            .filter_map(|&rider| self.uuid_of(rider))
            .map(|u| u.as_u128())
            .collect();
        let driver = self.entities.riding.riders(id).first();
        mob.pushed = driver.is_some_and(|d| self.bodies.get(d).is_some_and(|b| b.pushing));
        mob
    }
}

/// One mob whose sight a worker finds.
struct Seer<'a> {
    id: EntityId,
    entity: &'a Entity,
    /// How far it is told of mobs of other types.
    range: f64,
    /// The loose items that it looks for.
    wanted: &'a [String],
}

impl Seer<'_> {
    fn look(&self, around: &Around) -> Option<MobSense> {
        let mut mob = around.sense(self.id, self.entity)?;
        mob.near = around.near(mob.feet.into(), &mob.kind, self.range);
        mob.items = around.items(mob.feet.into(), self.wanted);
        Some(mob)
    }
}
