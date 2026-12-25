//! Where the head of a mob points: towards what it looks at, a step a tick.

use orewyn_shared::world::mobs::MobSenses;

/// The most that the head turns in a tick, and that it turns from the body, in degrees.
const HEAD_SPEED: f32 = 10.0;
pub(super) const HEAD_TURN: f32 = 75.0;
const HEAD_PITCH: f32 = 40.0;

/// The head a step after `was`, towards `look` or back to the body that faces `yaw`.
pub(super) fn turn(
    was: Option<[f32; 2]>,
    look: Option<[f64; 3]>,
    eye_y: f64,
    senses: &MobSenses<'_>,
    yaw: f32,
) -> [f32; 2] {
    let [was, _] = was.unwrap_or([yaw, 0.0]);
    let (to_yaw, pitch) = look.map_or((yaw, 0.0), |at| {
        let [x, z] = [at[0] - senses.feet[0], at[2] - senses.feet[2]];
        let up = at[1] - eye_y;
        #[allow(clippy::cast_possible_truncation, reason = "angles in degrees fit")]
        let angles = (
            z.atan2(x).to_degrees() as f32 - 90.0,
            -up.atan2(x.hypot(z)).to_degrees() as f32,
        );
        angles
    });
    let turn = wrap(to_yaw - was).clamp(-HEAD_SPEED, HEAD_SPEED);
    [wrap(was + turn), pitch.clamp(-HEAD_PITCH, HEAD_PITCH)]
}

/// An angle in degrees, from -180 to 180.
pub(super) fn wrap(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}
