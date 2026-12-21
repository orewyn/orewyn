//! Checks on where a player is: the pitch range and the distance of one tick.

use super::Flag;
use super::rules::Rules;
use super::state::Sample;

/// Vanilla clamps the pitch to this range, so a larger value is a modified
/// client. A small margin covers `f32` rounding.
const PITCH_LIMIT: f32 = 90.0 + 1e-3;

/// The most blocks a flying player may cover in one tick at the vanilla
/// fly speed: a spectator at the fastest scroll speed (about 4.4 blocks a
/// tick), with room for one late packet.
pub const MAX_FLYING: f64 = 10.0;
/// The most blocks a player who may not fly covers in one tick: above the
/// terminal speed of a fall (3.92) and of a sprint jump with speed effects.
pub const MAX_WALKING: f64 = 5.0;
/// The vanilla fly speed of the abilities.
const VANILLA_FLY_SPEED: f32 = 0.05;

/// The most blocks a player may cover in one tick, from its abilities. A
/// plugin that raises the fly speed raises the limit with it.
///
/// ponytail: a ceiling, not a prediction. Upgrade path: a vanilla movement
/// prediction from the inputs, effects and collisions of 0.2.0, as the
/// prediction engines of modern anti-cheats do.
#[must_use]
pub fn limit(may_fly: bool, fly_speed: f32, rules: &Rules) -> f64 {
    if !may_fly {
        return rules.max_walking;
    }
    rules.max_flying * f64::from((fly_speed / VANILLA_FLY_SPEED).max(1.0))
}

/// Flags a pitch outside the range vanilla allows.
#[must_use]
pub fn pitch(now: &Sample) -> Option<Flag> {
    (now.rot[1].abs() > PITCH_LIMIT).then_some(Flag::Pitch(now.rot[1]))
}

/// Flags a client that flies although the player may not fly.
#[must_use]
pub const fn fly(flying: bool, may_fly: bool) -> Option<Flag> {
    if flying && !may_fly {
        Some(Flag::Fly)
    } else {
        None
    }
}

/// Ticks of movement that one tick may carry when packets arrive late,
/// from the round trip in milliseconds: a packet held back by the network
/// arrives with the next ones. At most `cap_ms` of it counts.
///
/// ponytail: the round trip stands in for the jitter, which the host does
/// not measure. Upgrade path: a ping-and-answer bracket (0.2.0), so moves are
/// checked against the tick the client had seen.
#[must_use]
pub fn late_ticks(latency_ms: Option<u32>, cap_ms: u32) -> f64 {
    f64::from(latency_ms.unwrap_or(0).min(cap_ms) / 50)
}

/// The limit of [`limit`] widened for a late connection: half of the
/// limit for each tick that may arrive late.
#[must_use]
pub fn with_latency(limit: f64, latency_ms: Option<u32>, cap_ms: u32) -> f64 {
    limit + late_ticks(latency_ms, cap_ms) * limit / 2.0
}

/// Flags a move of more than `limit` blocks since the last tick. A move to
/// another world is the host's doing, never a flag.
#[must_use]
pub fn speed(last: &Sample, now: &Sample, limit: f64) -> Option<Flag> {
    if last.world != now.world {
        return None;
    }
    let squared: f64 = last
        .pos
        .iter()
        .zip(now.pos.iter())
        .map(|(a, b)| (b - a) * (b - a))
        .sum();
    (squared > limit * limit).then(|| Flag::Speed(sqrt(squared)))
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
        assert_eq!(speed(&at(0.0, 0.0), &at(4.4, 0.0), MAX_FLYING), None);
        assert_eq!(
            speed(&at(0.0, 0.0), &at(1000.0, 0.0), MAX_FLYING),
            Some(Flag::Speed(1000.0))
        );
    }

    #[test]
    fn a_move_to_another_world_is_not_flagged() {
        let mut far = at(5000.0, 0.0);
        far.world = [2; 8];
        assert_eq!(speed(&at(0.0, 0.0), &far, MAX_FLYING), None);
    }

    #[test]
    fn flying_is_flagged_only_without_permission() {
        assert_eq!(fly(true, false), Some(Flag::Fly));
        assert_eq!(fly(true, true), None);
        assert_eq!(fly(false, false), None);
    }

    #[test]
    fn a_late_connection_widens_the_limit() {
        assert!((with_latency(10.0, None, 1000) - 10.0).abs() < 1e-9);
        assert!((with_latency(10.0, Some(40), 1000) - 10.0).abs() < 1e-9);
        assert!((with_latency(10.0, Some(100), 1000) - 20.0).abs() < 1e-9);
        assert!((with_latency(10.0, Some(60_000), 1000) - 110.0).abs() < 1e-9);
    }

    #[test]
    fn the_limit_follows_the_abilities() {
        assert!((limit(false, 0.05, &Rules::default()) - MAX_WALKING).abs() < 1e-9);
        assert!((limit(true, 0.05, &Rules::default()) - MAX_FLYING).abs() < 1e-9);
        assert!((limit(true, 0.2, &Rules::default()) - 4.0 * MAX_FLYING).abs() < 1e-6);
        assert!((limit(true, 0.01, &Rules::default()) - MAX_FLYING).abs() < 1e-9);
        assert!(matches!(
            speed(&at(0.0, 0.0), &at(7.0, 0.0), limit(false, 0.05, &Rules::default())),
            Some(Flag::Speed(d)) if (d - 7.0).abs() < 1e-9
        ));
    }
}
