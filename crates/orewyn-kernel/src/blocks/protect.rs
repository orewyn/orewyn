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
        let access = &self.commands.access;
        let radius = access.live().world.spawn_protection_radius();
        if radius == 0 || self.level_of(player) > 0 || !access.has_operators() {
            return Ok(());
        }
        let Some(world) = self.members.get(&player) else {
            return Ok(());
        };
        let overworld = self.chunks.get(world).is_some_and(|c| {
            let dimension = c.dimension();
            dimension != Dimension::NETHER && dimension != Dimension::END
        });
        let Some(row) = self.worlds.row(world).filter(|_| overworld) else {
            return Ok(());
        };
        let (sx, _, sz) = row.spawn;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let [sx, sz] = [sx.floor() as i64, sz.floor() as i64];
        let far = (i64::from(x) - sx).abs().max((i64::from(z) - sz).abs());
        if far <= i64::from(radius) {
            return Err("protected by the spawn".to_owned());
        }
        Ok(())
    }
}
