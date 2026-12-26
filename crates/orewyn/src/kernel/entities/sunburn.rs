//! Daylight sets the undead on fire, as `Mob.isSunBurnTick` of 26.4.1. The fire is that of
//! any mob ([`super::wounds`]).
//!
//! `ponytail:` a helmet keeps the fire off and does not wear out in the sun. Upgrade path:
//! the durability of the gear of mobs.

use crate::kernel::entities::Role;
use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::entities::sizes::living_size;
use crate::kernel::environment::surroundings::Cells;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;

/// The ticks that the sun sets a mob on fire for: 8 seconds.
const FIRE: i32 = 160;
const SALT: u64 = 0x0073_756e;

impl State {
    /// Sets the monsters in the sun on fire, now and then.
    pub(crate) fn tick_sunburn(&mut self) {
        let mut burning = self.entities.all.with(Role::Living);
        burning.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| e.owner.is_none() && !e.wounds.is_dying() && self.simulates(e))
        });
        burning.retain(|&id| self.stands_in_the_sun(id));
        for id in burning {
            if let Some(e) = self.entities.all.get_mut(&id) {
                e.wounds.exposure.fire = e.wounds.exposure.fire.max(FIRE);
            }
        }
    }

    /// Whether the sun catches the mob `id` in this tick.
    fn stands_in_the_sun(&self, id: EntityId) -> bool {
        self.monster_of(id).is_some_and(|m| m.burns) && self.sun_on(id).is_some()
    }

    fn sun_on(&self, id: EntityId) -> Option<()> {
        let e = self.entities.all.get(&id)?;
        let gear = e.gear.as_deref();
        if gear.is_some_and(|g| g.get(EquipmentSlot::Head).is_some()) {
            return None;
        }
        let chunks = self.chunks.get(e.world())?;
        let darken = chunks.sky_darken();
        if !chunks.has_day() || !chunks.dimension().sky_light || darken >= 4 {
            return None;
        }
        let (width, height, eyes) = living_size(e.kind.info()?.name)?;
        let eyes = if e.life.is_baby() { eyes / 2.0 } else { eyes };
        let [x, y, z] = e.position;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let eye = [x, y + f64::from(eyes), z].map(|v| v.floor() as i32);
        let sky = chunks.light(eye)?.0;
        // `getLightLevelDependentMagicValue` of the sky light at its eyes.
        let level = f32::from(sky.saturating_sub(darken)) / 15.0;
        let bright = level / (4.0 - 3.0 * level);
        if sky < 15 || bright <= 0.5 || chunks.rains_at(eye) {
            return None;
        }
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        if f64::from(random.next_below(30_000)) / 1000.0 >= f64::from((bright - 0.4) * 2.0) {
            return None;
        }
        let registry = chunks.registry()?;
        let cells = Cells { chunks, registry };
        let at = cells.around(e.position, width.into(), height.into());
        (!at.water && !at.powder_snow).then_some(())
    }
}
