//! How far a player reaches, and whether it may build there.

use crate::model::GameMode;
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::{store::EntityId, tick::State};

/// The farthest a player reaches from the eyes to a block: vanilla's 4.5 or 5 and its allowance
/// of 1.
const REACH: f64 = 6.0;
/// The height of the eyes of a standing player.
pub(super) const EYES: f64 = 1.62;

impl State {
    /// Whether the player is close enough to the block and its game mode lets it build.
    /// Returns whether it builds in creative mode.
    pub(crate) fn may_build(&mut self, player: EntityId, [x, y, z]: Pos) -> Result<bool, String> {
        let creative = match self.game_mode(player) {
            GameMode::Creative => true,
            GameMode::Survival => false,
            other => return Err(format!("no building in {} mode", other.name())),
        };
        if !self.reaches(player, [x, y, z]) {
            return Err("out of reach".to_owned());
        }
        self.inside_border(player, [[x, y, z]])?;
        self.outside_protection(player, [x, y, z])?;
        Ok(creative)
    }

    /// Refuses a use of a block outside the world border, as vanilla does.
    pub(super) fn inside_border(
        &mut self,
        player: EntityId,
        blocks: impl IntoIterator<Item = Pos>,
    ) -> Result<(), String> {
        let Some(bounds) = self.bounds_of(player) else {
            return Ok(());
        };
        let inside = |[x, _, z]: Pos| bounds.contains(f64::from(x), f64::from(z), 0.0);
        if blocks.into_iter().all(inside) {
            Ok(())
        } else {
            Err("outside the world border".to_owned())
        }
    }

    /// The eyes of the player and the end of what a hand reaches along the look:
    /// vanilla's `block_interaction_range` without modifiers.
    pub(crate) fn sight(
        &mut self,
        player: EntityId,
        [yaw, pitch]: [f32; 2],
    ) -> Option<([f64; 3], [f64; 3])> {
        let reach = match self.game_mode(player) {
            GameMode::Creative => 5.0,
            _ => 4.5,
        };
        let at = self.activity.positions.get(&player)?;
        let eyes = [at.x, at.y + EYES, at.z];
        let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
        let along = [
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        Some((eyes, std::array::from_fn(|a| eyes[a] + along[a] * reach)))
    }

    pub(crate) fn reaches(&mut self, player: EntityId, pos: Pos) -> bool {
        self.within(player, pos, REACH)
    }

    /// Whether the player's eyes are within `far` of the block.
    pub(super) fn within(&self, player: EntityId, [x, y, z]: Pos, far: f64) -> bool {
        let Some(p) = self.activity.positions.get(&player) else {
            return false;
        };
        let off = |eye: f64, low: i32| {
            let low = f64::from(low);
            (low - eye).max(eye - low - 1.0).max(0.0)
        };
        let (dx, dy, dz) = (off(p.x, x), off(p.y + EYES, y), off(p.z, z));
        dx * dx + dy * dy + dz * dz <= far * far
    }
}
