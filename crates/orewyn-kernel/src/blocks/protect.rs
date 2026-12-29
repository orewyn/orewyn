//! `spawn-protection`: only operators change and use blocks near the spawn point, as in
//! vanilla.

use orewyn_shared::world::Dimension;
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::{store::EntityId, tick::State};

impl State {
    /// Refuses blocks outside the world border or under spawn protection.
    pub(crate) fn may_change_all(
        &mut self,
        player: EntityId,
        blocks: impl IntoIterator<Item = Pos> + Clone,
    ) -> Result<(), String> {
        self.inside_border(player, blocks.clone())?;
        blocks
            .into_iter()
            .try_for_each(|at| self.outside_protection(player, at))
    }

    /// Refuses the block to a player whom spawn protection keeps away from it. It
    /// applies to overworlds, and only while somebody is an operator.
    pub(super) fn outside_protection(
        &self,
        player: EntityId,
        [x, _, z]: Pos,
    ) -> Result<(), String> {
        if self
            .protected_square(player)
            .is_some_and(|square| square.holds(x, z))
        {
            return Err("protected by the spawn".to_owned());
        }
        Ok(())
    }

    /// The columns that spawn protection keeps the player away from.
    pub(crate) fn protected_square(&self, player: EntityId) -> Option<Square> {
        let access = &self.commands.access;
        let radius = access.live().world.spawn_protection_radius();
        if radius == 0 || self.level_of(player) > 0 || !access.has_operators() {
            return None;
        }
        let world = self.members.get(&player)?;
        let overworld = self.chunks.get(world).is_some_and(|c| {
            let dimension = c.dimension();
            dimension != Dimension::NETHER && dimension != Dimension::END
        });
        let (sx, _, sz) = self.worlds.row(world).filter(|_| overworld)?.spawn;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let centre = [sx.floor() as i64, sz.floor() as i64];
        Some(Square {
            centre,
            radius: i64::from(radius),
        })
    }
}

/// The columns within `radius` blocks of `centre`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Square {
    centre: [i64; 2],
    radius: i64,
}

impl Square {
    pub(crate) fn holds(self, x: i32, z: i32) -> bool {
        let [sx, sz] = self.centre;
        let far = (i64::from(x) - sx).abs().max((i64::from(z) - sz).abs());
        far <= self.radius
    }
}
