//! Where an elytra takes a player in one tick: the look bends the speed, a
//! dive turns height into speed and a climb turns it back.

use super::{FALL_DRAG, GRAVITY, length, sin_cos};

/// What a tick leaves of the speed ahead: the client's `f32`.
const AHEAD_DRAG: f64 = 0.990_000_009_536_743_2;

/// The motion of the next tick of a glide, from the speed and the yaw and
/// pitch.
#[must_use]
pub fn glide([mut x, mut y, mut z]: [f64; 3], rot: [f32; 2]) -> [f64; 3] {
    let (yaw_sin, yaw_cos) = sin_cos(rot[0]);
    let (down, level) = sin_cos(rot[1]);
    let look = [-yaw_sin, yaw_cos];
    let speed = length(x, z);
    let lift = level * level;
    let looks_ahead = level.abs() > 1e-9;
    y += GRAVITY * (lift * 0.75 - 1.0);
    if y < 0.0 && looks_ahead {
        let turned = y * -0.1 * lift;
        x += look[0] * turned;
        y += turned;
        z += look[1] * turned;
    }
    if down < 0.0 && looks_ahead {
        let turned = speed * -down * 0.04;
        x -= look[0] * turned;
        y += turned * 3.2;
        z -= look[1] * turned;
    }
    if looks_ahead {
        x += (look[0] * speed - x) * 0.1;
        z += (look[1] * speed - z) * 0.1;
    }
    [x * AHEAD_DRAG, y * FALL_DRAG, z * AHEAD_DRAG]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dive_gains_speed_and_a_level_glide_sinks_slowly() {
        let mut dive = [0.0, 0.0, 0.0];
        let mut level = [0.0, 0.0, 1.0];
        for _ in 0..40 {
            dive = glide(dive, [0.0, 45.0]);
            level = glide(level, [0.0, 0.0]);
        }
        assert!(dive[2] > 0.5 && dive[1] < -0.5, "{dive:?}");
        assert!(level[1] < 0.0 && level[1] > -0.2, "{level:?}");
    }
}
