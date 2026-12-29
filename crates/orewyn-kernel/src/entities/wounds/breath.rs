//! The breath of mobs that swim: who holds it where, who takes it anew, and the flopping of a
//! fish on land.

use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::combat::{Exposure, MAX_AIR, Surroundings};
use crate::kernel::entities::walkers::{AMPHIBIANS, DIVERS, WADERS};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// The ticks under water that one of the air of an [`Exposure`] lasts: with them, its
/// [`MAX_AIR`] lasts the 4,800 ticks of vanilla's dolphin.
const LASTS: u64 = 16;

/// One tick of the breath of a diver: at the surface it takes all its air at once, and under
/// water most ticks use none of it. Once the air is gone, it drowns as others do.
///
/// `ponytail:` its air is saved on the scale of a player, so vanilla loads a dolphin with less
/// than it can hold, which surfaces sooner. Upgrade path: the most air of each type, here and
/// in the saved `Air`.
fn dive(exposure: &mut Exposure, at: &mut Surroundings, tick: u64) {
    if !at.eyes_in_water {
        exposure.air = MAX_AIR;
    } else if exposure.air > 0 && !tick.is_multiple_of(LASTS) {
        (at.water_breathing, at.holds_air) = (true, true);
    }
}

impl State {
    /// A fish or a squid holds its breath out of water, not in it, and a fish flops about on the
    /// floor.
    pub(super) fn out_of_water(&mut self, id: EntityId, at: &mut Surroundings) {
        let tick = self.tick;
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let Some((swims, drifts)) = e.living.as_ref().map(|b| (b.swims, b.drifts)) else {
            return;
        };
        let is = |types: &[&str]| e.kind.info().is_some_and(|k| types.contains(&k.name));
        if is(DIVERS) {
            return dive(&mut e.wounds.exposure, at, tick);
        }
        if is(AMPHIBIANS) || is(WADERS) || !(swims || drifts) {
            return;
        }
        at.eyes_in_water = !at.water;
        if at.water {
            e.wounds.exposure.air = MAX_AIR;
            return;
        }
        if !swims || !e.on_ground || e.no_ai || e.wounds.is_dying() {
            return;
        }
        let (high, low) = e.uuid.as_u64_pair();
        let mut random = TickRandom::new(&[high, low, tick]);
        let mut side = || f64::from(random.next_between(-50, 50)) / 1000.0;
        e.velocity = [
            e.velocity[0] + side(),
            e.velocity[1] + 0.4,
            e.velocity[2] + side(),
        ];
        (e.on_ground, e.pushed) = (false, true);
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return;
        };
        // The one sound whose name is not the type's.
        let kind = if kind == "pufferfish" {
            "puffer_fish"
        } else {
            kind
        };
        let (world, at) = (e.world().clone(), e.position);
        let neutral = SoundCategory::Neutral;
        let flop = format!("entity.{kind}.flop");
        self.sound_near(&world, at, &flop, neutral, (1.0, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diver_holds_its_breath_for_4800_ticks_and_then_drowns_each_second() {
        let mut exposure = Exposure::default();
        let harmed: Vec<u64> = (1..=4_860)
            .filter(|&tick| {
                let mut at = Surroundings {
                    eyes_in_water: true,
                    water: true,
                    ..Surroundings::default()
                };
                dive(&mut exposure, &mut at, tick);
                !exposure.tick_as(&at, tick, -1).is_empty()
            })
            .collect();
        assert_eq!(harmed, [4_820, 4_840, 4_860]);
    }
}
