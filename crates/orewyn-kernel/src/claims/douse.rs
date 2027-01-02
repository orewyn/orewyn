//! The burning players, mobs and arrows that claimed powder snow put out: what the snow does
//! to the body is the core's, what the body does to the snow is the plugin's
//! ([ADR-3681](../../../../docs/adr/ADR-3681-plugins-melt-powder-snow.md)).

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::packed;

use crate::kernel::events::wire::HitTarget;
use crate::kernel::slot::port::Ask;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// A burning body that a block put out.
#[derive(Debug, Clone, PartialEq)]
pub struct Doused {
    /// The block, as a packed position.
    pub at: u64,
    /// Who was burning.
    pub who: HitTarget,
    /// Whether who was burning may change the block.
    pub may_interact: bool,
}

/// A doused body that waits for the plugin of the number `owner`.
#[derive(Debug)]
pub(crate) struct Douse {
    pub(super) owner: u16,
    pub(super) doused: Doused,
}

impl State {
    pub(super) fn call_douses(&mut self, world: &str, douses: &[Douse]) {
        let Some(&Douse { owner, .. }) = douses.first() else {
            return;
        };
        let bodies = douses.iter().map(|d| d.doused.clone()).collect();
        self.lend(world, owner, Ask::Douses(bodies));
    }

    /// Notes that the powder snow at `pos` put out `id`, if a plugin claims it. Whether one
    /// does, so that the core leaves the block to it.
    pub(crate) fn doused(
        &mut self,
        world: &str,
        pos: Pos,
        id: EntityId,
        may_interact: bool,
    ) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let claimed = &chunks.ticks.claimed;
        let owner = BlockView::state(chunks, pos).and_then(|s| claimed.owner(s, BlockHook::Douse));
        let Some(owner) = owner else {
            return false;
        };
        let who = if self.members.contains_key(&id) {
            HitTarget::Player(self.handles.ensure(id))
        } else if let Some(entity) = self.spawned_target(world, id) {
            HitTarget::Entity(entity)
        } else {
            return true;
        };
        let doused = Doused {
            at: packed::block(pos.into()),
            who,
            may_interact,
        };
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.ticks.claimed.douses.push(Douse { owner, doused });
        }
        true
    }

    /// Gives the plugins those that their blocks put out, in the tick in which it happened.
    pub(crate) fn run_douses(&mut self) {
        let waiting = self
            .chunks
            .iter()
            .any(|(_, c)| !c.ticks.claimed.douses.is_empty());
        if waiting {
            self.run_claimed();
        }
    }
}
