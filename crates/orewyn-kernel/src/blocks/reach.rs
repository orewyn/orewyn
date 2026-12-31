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
        let creative = builds_in_creative(self.game_mode(player))?;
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
    pub fn within(&self, player: EntityId, [x, y, z]: Pos, far: f64) -> bool {
        self.activity
            .positions
            .get(&player)
            .is_some_and(|p| within([p.x, p.y, p.z], [x, y, z], far))
    }
}

/// Whether a player of game mode `mode` builds in creative mode; an error when it builds
/// nothing.
fn builds_in_creative(mode: GameMode) -> Result<bool, String> {
    match mode {
        GameMode::Creative => Ok(true),
        GameMode::Survival => Ok(false),
        other => Err(format!("no building in {} mode", other.name())),
    }
}

/// Whether the eyes of a player whose feet are at `feet` are within `far` of the block.
fn within([px, py, pz]: [f64; 3], [x, y, z]: Pos, far: f64) -> bool {
    let off = |eye: f64, low: i32| {
        let low = f64::from(low);
        (low - eye).max(eye - low - 1.0).max(0.0)
    };
    let (dx, dy, dz) = (off(px, x), off(py + EYES, y), off(pz, z));
    dx * dx + dy * dy + dz * dz <= far * far
}

/// Whether a player in this game mode, with its feet at `feet`, builds at `pos` as far as
/// game mode and reach decide.
pub(crate) fn hand_builds(mode: GameMode, feet: [f64; 3], pos: Pos) -> bool {
    builds_in_creative(mode).is_ok() && within(feet, pos, REACH)
}
