//! Checks on where a player is: the pitch range and the distance of one tick.

use super::Flag;
use super::state::Sample;

/// Vanilla clamps the pitch to this range, so a larger value is a modified
/// client. A small margin covers `f32` rounding.
const PITCH_LIMIT: f32 = 90.0 + 1e-3;

/// The most blocks a player may cover in one tick, on any axis together.
///
/// ponytail: players are spectators until 0.2.0, so this is the ceiling of a
/// spectator flying at the fastest scroll speed (about 4.4 blocks a tick),
/// with room for one late packet. Upgrade path: a vanilla movement
/// prediction from the abilities, effects and collisions of 0.2.0, as the
/// prediction engines of modern anti-cheats do.
pub const MAX_BLOCKS_PER_TICK: f64 = 10.0;

/// Flags a pitch outside the range vanilla allows.
#[must_use]
pub fn pitch(now: &Sample) -> Option<Flag> {
    (now.rot[1].abs() > PITCH_LIMIT).then_some(Flag::Pitch(now.rot[1]))
}

/// Flags a move of more than [`MAX_BLOCKS_PER_TICK`] since the last tick.
/// A move to another world is the host's doing, never a flag.
#[must_use]
pub fn speed(last: &Sample, now: &Sample) -> Option<Flag> {
    if last.world != now.world {
        return None;
    }
    let squared: f64 = last
        .pos
        .iter()
        .zip(now.pos.iter())
        .map(|(a, b)| (b - a) * (b - a))
        .sum();
    (squared > MAX_BLOCKS_PER_TICK * MAX_BLOCKS_PER_TICK).then(|| Flag::Speed(sqrt(squared)))
}

/// The square root by Newton's method: `no_std` has no `f64::sqrt`. Only
/// alerts show it, so a relative error of 1e-12 is plenty.
fn sqrt(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut r = if x > 1.0 { x / 2.0 } else { 1.0 };
    for _ in 0..64 {
        let next = 0.5 * (r + x / r);
        if (next - r).abs() <= r * 1e-12 {
            return next;
        }
        r = next;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, pitch: f32) -> Sample {
        Sample {
            world: [1; 8],
            pos: [x, 64.0, 0.0],
            rot: [0.0, pitch],
        }
    }

    #[test]
    fn a_pitch_in_range_passes_and_one_past_straight_down_is_flagged() {
        assert_eq!(pitch(&at(0.0, 90.0)), None);
        assert_eq!(pitch(&at(0.0, -90.0)), None);
        assert_eq!(pitch(&at(0.0, 91.0)), Some(Flag::Pitch(91.0)));
        assert_eq!(pitch(&at(0.0, -180.0)), Some(Flag::Pitch(-180.0)));
    }

    #[test]
    fn a_fast_flight_passes_and_a_jump_of_a_thousand_blocks_is_flagged() {
        assert_eq!(speed(&at(0.0, 0.0), &at(4.4, 0.0)), None);
        assert_eq!(
            speed(&at(0.0, 0.0), &at(1000.0, 0.0)),
            Some(Flag::Speed(1000.0))
        );
    }

    #[test]
    fn a_move_to_another_world_is_not_flagged() {
        let mut far = at(5000.0, 0.0);
        far.world = [2; 8];
        assert_eq!(speed(&at(0.0, 0.0), &far), None);
    }
}
