//! Where the head of a mob points, and how the body follows it.

use orewyn_shared::world::mobs::MobSenses;

use super::look::wrap;

/// The most that the head turns in a tick, and that it turns from the body, in degrees.
const HEAD_SPEED: f32 = 10.0;
const HEAD_TURN: f32 = 75.0;
const HEAD_PITCH: f32 = 40.0;

/// The yaw and pitch of the head from tick to tick.
#[derive(Debug, Default)]
pub(super) struct Head(Option<[f32; 2]>);

impl Head {
    /// Turns a step towards `look`, or back to the body at `yaw`. Returns the yaw of the
    /// body and the head. A head that turns further than the neck goes: the body of a mob
    /// that stands follows it, and one that `walks` holds it back, so as to keep its way.
    pub(super) fn turn(
        &mut self,
        senses: &MobSenses<'_>,
        look: Option<[f64; 3]>,
        eye_y: f64,
        mut yaw: f32,
        walks: bool,
    ) -> (f32, [f32; 2]) {
        let [was, _] = self.0.unwrap_or([yaw, 0.0]);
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
        let mut head = [wrap(was + turn), pitch.clamp(-HEAD_PITCH, HEAD_PITCH)];
        self.0 = Some(head);
        let neck = wrap(head[0] - yaw);
        if neck.abs() > HEAD_TURN {
            if walks {
                head[0] = wrap(yaw + HEAD_TURN.copysign(neck));
                self.0 = Some(head);
            } else {
                yaw = wrap(head[0] - HEAD_TURN.copysign(neck));
            }
        }
        (yaw, head)
    }
}
