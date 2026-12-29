//! Targets, which give a signal for a while when a projectile hits them.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::{Flags, Host, Kind, Redstone, TickPriority};

/// The signal of a hit at `point` on a face of a target, 1 to 15. The point is on a face, so
/// of the distances from the middle the largest is that face's, and the next is how far the hit
/// is from the middle of the face.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 0 to 15"
)]
fn target_strength(point: [f64; 3]) -> u8 {
    let mut off = point.map(|v| (v - v.floor() - 0.5).abs());
    off.sort_by(f64::total_cmp);
    let near = ((0.5 - off[1]) / 0.5).clamp(0.0, 1.0);
    ((15.0 * near).ceil() as u8).max(1)
}

impl Redstone {
    /// A big dripleaf tilts all the way. On a target, a hit nearer to the middle of a face gives
    /// more, for longer from an arrow, and a target that still shows an earlier hit ignores it.
    /// The signal of the hit for a target, `None` for another block.
    pub fn projectile_hit<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        point: [f64; 3],
        arrow: bool,
    ) -> Option<u8> {
        let state = h.state(pos);
        let i = self.table.info(state);
        if i.kind != Kind::Target {
            if i.kind == Kind::BigDripleaf {
                self.dripleaf_hit(h, pos, state);
            }
            return None;
        }
        let strength = target_strength(point);
        if !h.has_scheduled_tick(pos, i.block) {
            let new = self.table.with_power(state, strength);
            h.set_state(pos, new, Flags::ALL);
            let ticks = if arrow { 20 } else { 8 };
            h.schedule_tick(pos, i.block, ticks, TickPriority::Normal);
        }
        Some(strength)
    }

    /// A power that no scheduled tick will end goes at once.
    pub(crate) fn target_placed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        if i.power > 0 && !h.has_scheduled_tick(pos, i.block) {
            h.set_state(pos, self.table.with_power(state, 0), Flags::SHAPES);
        }
    }

    pub(crate) fn target_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.table.info(state).power > 0 {
            let off = self.table.with_power(state, 0);
            h.set_state(pos, off, Flags::ALL);
        }
    }
}
