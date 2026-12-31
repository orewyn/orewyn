//! What `can-build` of `host:players/state` answers: the decision of the core for a hand,
//! from what the last tick published.

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::behaviour::Pos;

use super::Worlds;
use super::permissions::operator::BUILD_AT_SPAWN;
use crate::kernel::blocks::protect::Square;
use crate::kernel::blocks::reach::hand_builds;

impl Worlds {
    /// Whether the player may change the block at `pos` of its world: its game mode, its
    /// reach, the world border and spawn protection decide.
    ///
    /// # Errors
    ///
    /// A stale handle, or a player or world before its first tick.
    pub fn can_build(&self, player: Handle, pos: Pos) -> Result<bool, String> {
        let row = self.client(player)?;
        if !hand_builds(row.mode, row.position, pos) {
            return Ok(false);
        }
        let world = self.world_of(player).and_then(|id| self.row(&id));
        let world = world.ok_or("the player is in no world")?;
        let state = self.state_of(world.handle)?;
        let [x, _, z] = pos;
        if !state
            .border
            .bounds()
            .contains(f64::from(x), f64::from(z), 0.0)
        {
            return Ok(false);
        }
        let access = self.access()?.access;
        let bypasses = self.may(player, BUILD_AT_SPAWN)?;
        let square = Square::around(&access, bypasses, state.overworld, world.spawn);
        Ok(!square.is_some_and(|square| square.holds(x, z)))
    }
}
