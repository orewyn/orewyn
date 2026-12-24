//! Daylight detectors, as vanilla's `DaylightDetectorBlock`.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::Prop;
use crate::vanilla::redstone::{Flags, Host, Redstone};

impl Redstone {
    /// Gives the signal of the sky light and the sun (`updateSignalStrength`).
    pub(crate) fn read_daylight<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let (sky, angle) = h.daylight(pos);
        let power = signal(sky, angle, i.inverted);
        if power != i.power {
            h.set_state(pos, self.table.with_power(state, power), Flags::ALL);
        }
    }

    /// A click switches between day and night.
    pub(crate) fn invert_detector<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) -> bool {
        let inverted = !self.table.info(state).inverted;
        let next = self.table.with_bool(state, Prop::Inverted, inverted);
        h.set_state(pos, next, Flags::SHAPES);
        self.read_daylight(h, pos, next);
        true
    }
}

/// The signal for an effective sky light and an angle of the sun in degrees. By day it leans
/// a fifth of the way towards noon, so it lasts longer in the morning and evening.
fn signal(sky: i32, degrees: f32, inverted: bool) -> u8 {
    use std::f32::consts::{PI, TAU};
    let mut level = sky;
    if inverted {
        level = 15 - level;
    } else if level > 0 {
        let mut angle = degrees.to_radians();
        let noon = if angle < PI { 0.0 } else { TAU };
        angle += (noon - angle) * 0.2;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "a light level times a cosine"
        )]
        let dimmed = (level as f32 * angle.cos()).round() as i32;
        level = dimmed;
    }
    u8::try_from(level.clamp(0, 15)).unwrap_or(0)
}
