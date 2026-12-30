//! A block that a plugin claims for `build` asks its plugin before the core builds a golem or
//! the wither of it ([ADR-3055](../../../../docs/adr/ADR-3055-plugins-build-mobs-of-blocks.md)).

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::packed;

use crate::kernel::blocks::protect::Square;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::border::Bounds;

use super::level::Level;

/// What the player of a `build` call may not change; nothing for a dispenser.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeepOut {
    border: Option<Bounds>,
    spawn: Option<Square>,
}

impl KeepOut {
    fn allows(self, [x, _, z]: Pos) -> bool {
        let inside = |b: Bounds| b.contains(f64::from(x), f64::from(z), 0.0);
        self.border.is_none_or(inside) && !self.spawn.is_some_and(|s| s.holds(x, z))
    }
}

impl Ask {
    /// What the call keeps its player from, if it is of `build`.
    pub(super) const fn keep_out(&self) -> Option<KeepOut> {
        match self {
            Self::Build { keep_out, .. } => Some(*keep_out),
            _ => None,
        }
    }
}

impl State {
    /// Lets the plugin that claims `build` of `head` build at `pos`; whether it took it.
    pub(crate) fn build_claimed(
        &mut self,
        world: &str,
        pos: Pos,
        head: u32,
        player: Option<EntityId>,
    ) -> bool {
        let owner = self
            .chunks
            .get(world)
            .and_then(|c| c.ticks.claimed.owner(head, BlockHook::Build));
        let Some(owner) = owner else {
            return false;
        };
        let keep_out = player.map_or_else(KeepOut::default, |player| KeepOut {
            border: self.bounds_of(player),
            spawn: self.protected_square(player),
        });
        let ask = Ask::Build {
            at: packed::block(pos.into()),
            head,
            player: player.map(|p| self.handles.ensure(p)),
            keep_out,
        };
        let taken = matches!(self.lend(world, owner, ask), Some(Done::Taken(true)));
        self.run_claimed();
        taken
    }
}

impl Level {
    /// Whether the player of this `build` call may change the block at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a call that is not of `build`.
    pub fn can_change(&mut self, world: Handle, at: u64) -> Result<bool, String> {
        self.check(world)?;
        let keep_out = self
            .stock
            .keep_out
            .ok_or("only a build hook knows who acts")?;
        Ok(keep_out.allows(packed::block_at(at).into()))
    }
}
