//! The breath of a mob that swims and breathes air.

use crate::kernel::combat::{Exposure, MAX_AIR, Surroundings};

/// The ticks under water that one of the air of an [`Exposure`] lasts: with them, its
/// [`MAX_AIR`] lasts the 4,800 ticks of vanilla's dolphin.
const LASTS: u64 = 16;

/// One tick of the breath of a diver: at the surface it takes all its air at once, and under
/// water most ticks use none of it. Once the air is gone, it drowns as others do.
///
/// `ponytail:` its air is saved on the scale of a player, so vanilla loads a dolphin with less
/// than it can hold, which surfaces sooner. Upgrade path: the most air of each type, here and
/// in the saved `Air`.
pub(super) fn dive(exposure: &mut Exposure, at: &mut Surroundings, tick: u64) {
    if !at.eyes_in_water {
        exposure.air = MAX_AIR;
    } else if exposure.air > 0 && !tick.is_multiple_of(LASTS) {
        (at.water_breathing, at.holds_air) = (true, true);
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
