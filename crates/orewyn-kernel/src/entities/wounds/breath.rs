//! The breath of mobs that swim: who holds it where, who takes it anew, and the flopping of a
//! fish or a guardian on land.

use orewyn_model::wire::{Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::combat::{DROWNS_AT, Exposure, MAX_AIR, Surroundings};
use crate::kernel::entities::walkers::{AMPHIBIANS, DIVERS, GUARDIANS, WADERS, WATER_WALKERS};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// The most air of vanilla's dolphin.
const DIVER_AIR: i32 = 4_800;

/// The most air that a mob of this type holds, in ticks.
pub(super) fn max_air(kind: &str) -> i32 {
    if DIVERS.contains(&kind) {
        DIVER_AIR
    } else {
        MAX_AIR
    }
}

/// Writes the air of a diver into `nbt`, which is saved with it, as vanilla's `Air`.
///
/// `ponytail:` only a diver's: the other mobs are saved without their air, and vanilla loads
/// them with all of it. Upgrade path: the most air of every type in [`max_air`], such as the
/// 6,000 of an axolotl.
pub(crate) fn write_air(kind: &str, exposure: &Exposure, nbt: &mut Vec<u8>) {
    if !DIVERS.contains(&kind) {
        return;
    }
    let mut entity = NbtCompound::decode_stored(&mut nbt.as_slice()).unwrap_or_default();
    let air = i16::try_from(exposure.air).unwrap_or(i16::MAX);
    entity.insert("Air", Nbt::Short(air));
    *nbt = encode_to_vec(&entity);
}

/// Takes up the `Air` of the saved `nbt` of a diver.
pub(crate) fn read_air(kind: &str, mut nbt: &[u8], exposure: &mut Exposure) {
    if !DIVERS.contains(&kind) {
        return;
    }
    let entity = NbtCompound::decode_stored(&mut nbt).unwrap_or_default();
    if let Some(Nbt::Short(air)) = entity.get("Air") {
        exposure.air = i32::from(*air).clamp(DROWNS_AT, exposure.max_air);
    }
}

/// At the surface a diver takes all its air at once.
fn dive(exposure: &mut Exposure, at: &Surroundings) {
    if !at.eyes_in_water {
        exposure.air = exposure.max_air;
    }
}

impl State {
    /// A fish or a squid holds its breath out of water, not in it, and a fish or a guardian
    /// flops about on the floor.
    pub(super) fn out_of_water(&mut self, id: EntityId, at: &mut Surroundings) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let Some((swims, drifts)) = e.living.as_ref().map(|b| (b.swim.is_some(), b.drifts)) else {
            return;
        };
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return;
        };
        let is = |types: &[&str]| types.contains(&kind);
        if is(DIVERS) {
            return dive(&mut e.wounds.exposure, at);
        }
        if is(AMPHIBIANS) || is(WADERS) || !(swims || drifts) {
            return;
        }
        if !is(GUARDIANS) {
            at.eyes_in_water = !at.water;
        }
        if at.water {
            e.wounds.exposure.air = MAX_AIR;
            return;
        }
        if swims && !is(WATER_WALKERS) && e.on_ground && !e.no_ai && !e.wounds.is_dying() {
            self.flop(id, kind);
        }
    }

    /// Throws a mob that lies on land up and aside, as a fish does, or harder as a guardian.
    fn flop(&mut self, id: EntityId, kind: &str) {
        let tick = self.tick;
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let (high, low) = e.uuid.as_u64_pair();
        let mut random = TickRandom::new(&[high, low, tick]);
        let guardian = GUARDIANS.contains(&kind);
        let (up, aside) = if guardian { (0.5, 400) } else { (0.4, 50) };
        let mut side = || f64::from(random.next_between(-aside, aside)) / 1000.0;
        e.velocity = [
            e.velocity[0] + side(),
            e.velocity[1] + up,
            e.velocity[2] + side(),
        ];
        (e.on_ground, e.pushed) = (false, true);
        // The client of a guardian plays its flop by itself.
        if guardian {
            return;
        }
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
        let mut exposure = Exposure::holding(max_air("dolphin"));
        let harmed: Vec<u64> = (1..=4_860)
            .filter(|&tick| {
                let at = Surroundings {
                    eyes_in_water: true,
                    water: true,
                    ..Surroundings::default()
                };
                dive(&mut exposure, &at);
                !exposure.tick_as(&at, tick, -1).is_empty()
            })
            .collect();
        assert_eq!(harmed, [4_820, 4_840, 4_860]);
    }
}
