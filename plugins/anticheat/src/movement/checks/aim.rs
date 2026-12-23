//! The sensitivity check: a mouse turns the camera in whole steps.
//!
//! Vanilla turns the pitch by `counts * step`, where `counts` is a whole
//! number of mouse counts and `step = (s * 0.6 + 0.2)^3 * 1.2` degrees for
//! the sensitivity `s` from 0 to 1. So every pitch change of a real player
//! is a multiple of one step, and the step is at least 0.0096 degrees. A
//! sum of several frames is still a multiple, so this survives the host
//! sampling once a tick. Aim assists and aimbots compute angles, and their
//! changes share no step that large. This is the idea behind the
//! "sensitivity" and "GCD" aim checks of open-source anti-cheats; the code
//! here is written from that description.
//!
//! Known false positives: the cinematic camera and mods that smooth the
//! mouse. So the check needs several windows in a row, and it only alerts.

use super::Flag;
use super::state::{Sample, State};

/// The smallest step vanilla can make: sensitivity 0.
pub const MIN_STEP: f64 = 0.2 * 0.2 * 0.2 * 1.2;
/// Changes smaller than this are rounding, not a turn.
const EPSILON: f64 = 1e-3;
/// Pitch changes in one window.
pub const WINDOW: u16 = 20;
/// Windows in a row with no mouse step before the check flags.
pub const WINDOWS_TO_FLAG: u16 = 3;
/// Changes larger than this in one tick are snaps, not mouse movement that
/// the step can describe; they are left out.
const MAX_DELTA: f64 = 45.0;
/// Vanilla clamps the pitch here, which breaks the multiples.
const CLAMP: f32 = 89.9;

/// The greatest common step of two angles, to within [`EPSILON`].
#[must_use]
pub fn step(a: f64, b: f64) -> f64 {
    let (mut a, mut b) = if a >= b { (a, b) } else { (b, a) };
    while b > EPSILON {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Adds the pitch change from `state.last` to `now`, and flags at the end
/// of the window when the windows in a row reach [`WINDOWS_TO_FLAG`].
pub fn observe(state: &mut State, now: &Sample) -> Option<Flag> {
    let (was, is) = (state.last.rot[1], now.rot[1]);
    if was.abs() >= CLAMP || is.abs() >= CLAMP || state.last.world != now.world {
        return None;
    }
    let delta = (f64::from(is) - f64::from(was)).abs();
    if !(EPSILON..=MAX_DELTA).contains(&delta) {
        return None;
    }
    let running = if state.samples == 0 {
        delta
    } else {
        step(f64::from(state.gcd), delta)
    };
    // ponytail: the running step is kept as f32 to fit the row; that is
    // finer than EPSILON for every angle here. Upgrade path: f64 if a
    // larger row is worth it.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "an angle fits f32, see above"
    )]
    let running32 = running as f32;
    state.gcd = running32;
    state.samples += 1;
    if state.samples < WINDOW {
        return None;
    }
    state.samples = 0;
    if running < MIN_STEP * 0.9 {
        state.aim_buffer += 1;
    } else {
        state.aim_buffer = 0;
    }
    if state.aim_buffer < WINDOWS_TO_FLAG {
        return None;
    }
    state.aim_buffer = 0;
    Some(Flag::Aim(running32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(pitch: f32) -> Sample {
        Sample {
            world: [1; 8],
            pos: [0.0; 3],
            rot: [0.0, pitch],
        }
    }

    /// Runs `ticks` pitch values through the check and counts the flags.
    fn flags(pitches: impl Iterator<Item = f32>) -> usize {
        let mut state = State::start(sample(0.0));
        let mut n = 0;
        for p in pitches {
            let now = sample(p);
            if observe(&mut state, &now).is_some() {
                n += 1;
            }
            state.last = now;
        }
        n
    }

    #[test]
    fn the_greatest_common_step_of_two_multiples_is_the_step() {
        assert!((step(0.45, 0.3) - 0.15).abs() < 1e-6);
    }

    /// A player at sensitivity 50%: whole counts, the pitch kept in `f32`
    /// as vanilla does, going up and down.
    #[test]
    fn a_mouse_at_any_sensitivity_is_never_flagged() {
        for s in [0.0f32, 0.25, 0.5, 1.0] {
            let f = s * 0.6 + 0.2;
            let unit = f * f * f * 1.2;
            let mut pitch = 0.0f32;
            let path = (0..400).map(|i| {
                let counts: [i16; 8] = [3, -7, 12, 1, -2, 25, -30, -2];
                pitch += unit * f32::from(counts[i % 8]);
                pitch
            });
            assert_eq!(flags(path), 0, "sensitivity {s}");
        }
    }

    /// An aim assist that eases the pitch towards a target by a fraction of
    /// the gap each tick.
    #[test]
    fn computed_aim_is_flagged() {
        let mut pitch = 0.0f32;
        let path = (0..400).map(|i| {
            let target = if (i / 10) % 2 == 0 { 30.0 } else { -20.0 };
            pitch += (target - pitch) * 0.37;
            pitch
        });
        assert!(flags(path) >= 5);
    }
}
