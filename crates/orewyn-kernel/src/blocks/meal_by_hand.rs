//! Bone meal of a hand on a block that a plugin claims it for.

use orewyn_shared::world::behaviour::{Held, Pos};
use orewyn_shared::world::ticks::Reaction;

use super::asked::{Source, Using};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Bone meal on a block that a plugin claims it for: whether the block took it, or `None`
    /// where the rule of the core stands.
    pub(super) fn meal_by_hand(
        &mut self,
        player: EntityId,
        hotbar: u8,
        pos: Pos,
    ) -> Result<Option<bool>, String> {
        let claimed = self.members.get(&player).cloned();
        let Some(world) = claimed.filter(|w| self.meal_owner(w, pos).is_some()) else {
            return Ok(None);
        };
        let creative = self.may_build(player, pos)?;
        let Some(held) = self.inventory(player).hotbar(hotbar).cloned() else {
            return Ok(None);
        };
        let taken = self.meal_claimed(&world, pos);
        if taken == Some(true) {
            let using = Using {
                hotbar,
                creative,
                held,
                source: Source::Item(Some(pos)),
                reaction: Reaction::default(),
                left: Held::UseOne,
            };
            self.finish_use(player, using)?;
        }
        Ok(taken)
    }
}
