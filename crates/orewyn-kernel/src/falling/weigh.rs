//! What a heavy block does when it lands: an anvil and the tip of a stalactite hurt who is
//! there.

use orewyn_shared::world::behaviour::{Fall, Pos};
use orewyn_shared::world::physics::Aabb;

use super::step::SIZE;
use super::{Faller, Struck, block_of};
use crate::kernel::blocks::write::Editor;

/// The least damage of a stalactite for each block that it falls.
const STALACTITE: u32 = 6;
/// The most that a landing does.
const MOST: f64 = 40.0;

impl Editor<'_> {
    /// Whether the state is the tip of a stalactite: dripstone, a sulfur spike or an icicle.
    fn hangs_as_tip(&self, state: u32) -> bool {
        let info = self.chunks.registry().and_then(|r| r.state(state));
        info.is_some_and(|info| {
            let has = |key: &str, value: &str| {
                let mut all = info.properties.iter();
                all.any(|(k, v)| &**k == key && v.starts_with(value))
            };
            has("vertical_direction", "down") && has("thickness", "tip")
        })
    }

    /// For the tip of a stalactite that is about to fall, how many blocks fall with it. The
    /// blocks above it started to fall first.
    pub(super) fn column_of(&self, [x, y, z]: Pos, state: u32) -> u32 {
        if !self.hangs_as_tip(state) {
            return 0;
        }
        let name = |state| self.chunks.registry().and_then(|r| r.block_name(state));
        let above = self.chunks.falls.iter().filter(|(_, f)| {
            let [fx, fy, fz] = block_of(f.position);
            f.time == 0 && [fx, fz] == [x, z] && fy > y && name(f.state) == name(state)
        });
        u32::try_from(above.count()).map_or(u32::MAX, |n| n.saturating_add(1))
    }

    /// Notes a landing that hurts: after the first block, an anvil does 2 for each block and
    /// a stalactite its length, at least 6.
    pub(super) fn weigh(&mut self, fall: &Fall, faller: &Faller) {
        let name = self
            .chunks
            .registry()
            .and_then(|r| r.block_name(fall.state));
        let (kind, each) = if name.is_some_and(|n| n.ends_with("anvil")) {
            ("falling_anvil", 2)
        } else if self.hangs_as_tip(fall.state) {
            ("falling_stalactite", faller.column.max(STALACTITE))
        } else {
            return;
        };
        let damage = ((fall.distance - 1.0).ceil() * f64::from(each)).clamp(0.0, MOST);
        #[expect(clippy::cast_possible_truncation, reason = "at most 40")]
        let damage = damage as f32;
        if damage > 0.0 {
            let at = Aabb::of_entity(faller.position.into(), SIZE, SIZE);
            self.chunks.falls.struck.push(Struck { at, kind, damage });
        }
    }
}
