//! The mobs whose minds are a plugin's: each world's mobs choose in one call, with what each
//! senses.

use std::collections::BTreeSet;

use orewyn_shared::world::mobs::{MobAction, MobBatch};

use super::Herd;
use super::around::NEAR;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// What each mob of the herds chooses, asked world by world, in the order of the herds
    /// and then of the IDs.
    ///
    /// `ponytail:` the tick waits for the call. Upgrade path: the inbox of the plugin
    /// ([#1595](https://github.com/orewyn/orewyn/issues/1595)).
    pub(super) fn think_remote(&self, herds: &[Herd]) -> Vec<(EntityId, MobAction)> {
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

    /// The mobs of a herd and what they sense, in the order of their IDs.
    pub(super) fn batch_of(&self, herd: &Herd) -> MobBatch {
        let mut batch = herd.around.shared();
        batch.mobs = (herd.ids.iter())
            .filter_map(|&id| {
                let mut mob = herd.around.sense(id, self.entities.all.get(&id)?)?;
                let range = self
                    .monster_of(id)
                    .map_or(NEAR, |m| m.follow_range.max(NEAR));
                mob.near = herd.around.near(mob.feet.into(), &mob.kind, range);
                let of_type = herd.mobs.as_deref().map_or(&[][..], |m| m.wants(&mob.kind));
                let wanted = self.entities.all.get(&id)?.wants_among(of_type);
                mob.items = herd.around.items(mob.feet.into(), wanted);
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
                Some(mob)
            })
            .collect();
        batch
    }
}
