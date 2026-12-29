//! The dash of a mount, such as a camel: the client of the rider who steers moves it on ahead
//! when they let go of the jump key.

use super::reins::{DASH_TICKS, Reins};
use crate::kernel::entities::camel;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// The ticks that a dash is shown at least.
const SHOWN: u64 = 5;

impl State {
    /// Dashes the mount that `player` steers, if it can: its jump was charged to `charged`,
    /// of 100.
    pub(crate) fn dash(&mut self, player: EntityId, charged: u8) {
        let Some((mob, mount)) = self.reins_of(player) else {
            return;
        };
        let tick = self.tick;
        let resting = self.entities.riding.dashes.contains_key(&mob);
        let Some(e) = self.entities.all.get_mut(&mob) else {
            return;
        };
        if !mount.dashes || resting || !e.on_ground || camel::sits(e) {
            return;
        }
        e.describe(camel::dash_flag(true));
        let (world, at) = (e.world().clone(), e.position);
        let sound = e.kind.info().map(|k| format!("entity.{}.dash", k.name));
        // As vanilla's client turns the charge of the bar into the strength of the jump.
        let amount = if charged >= 90 {
            1.0
        } else {
            0.4 + 0.4 * f64::from(charged) / 90.0
        };
        let riding = &mut self.entities.riding;
        riding.dashes.insert(mob, tick);
        (riding.reins.entry(mob))
            .or_insert_with(|| Reins::new(&mount, tick, at[1]))
            .leap(&mount, tick, amount);
        if let Some(sound) = sound {
            self.sound_near(&world, at, &sound, SoundCategory::Neutral, (1.0, 1.0));
        }
    }

    /// Ends the dashes that are over.
    pub(super) fn tick_dashes(&mut self) {
        let tick = self.tick;
        let dashes: Vec<_> = self.entities.riding.dashes.clone().into_iter().collect();
        for (mob, since) in dashes {
            let age = tick.saturating_sub(since);
            let over = age >= DASH_TICKS;
            let Some(e) = self.entities.all.get_mut(&mob) else {
                self.entities.riding.dashes.remove(&mob);
                continue;
            };
            if camel::shows_dash(e) && (over || (age > SHOWN && e.on_ground)) {
                e.describe(camel::dash_flag(false));
            }
            if !over {
                continue;
            }
            let (world, at) = (e.world().clone(), e.position);
            let sound = e
                .kind
                .info()
                .map(|k| format!("entity.{}.dash_ready", k.name));
            self.entities.riding.dashes.remove(&mob);
            if let Some(sound) = sound {
                self.sound_near(&world, at, &sound, SoundCategory::Neutral, (1.0, 1.0));
            }
        }
    }
}
