//! The methods of `Ctx` for a player's progress.

use alloc::string::ToString;
use alloc::vec::Vec;

use super::{Advancement, Frame, StatKind, advancement_of};
use crate::BlockPos;
use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::items::Item;
use crate::items::pack;
use crate::world::host::progress::{read, write};

impl Ctx {
    /// How far the player is with the advancement `id`.
    ///
    /// # Errors
    ///
    /// A stale handle, no such advancement, or the permission is missing.
    pub fn advancement(&self, player: PlayerHandle, id: &str) -> Result<Advancement, Error> {
        Ok(advancement_of(&read::advancement(player.to_wit(), id)?))
    }

    /// Gives every criterion of the advancement, which rewards and announces it as if
    /// the player had earned it.
    ///
    /// # Errors
    ///
    /// As [`Ctx::advancement`].
    pub fn grant_advancement(&mut self, player: PlayerHandle, id: &str) -> Result<(), Error> {
        Ok(write::grant(player.to_wit(), id, "")?)
    }

    /// Gives one criterion.
    ///
    /// # Errors
    ///
    /// As [`Ctx::advancement`], or no such criterion.
    pub fn grant_criterion(
        &mut self,
        player: PlayerHandle,
        id: &str,
        criterion: &str,
    ) -> Result<(), Error> {
        Ok(write::grant(player.to_wit(), id, criterion)?)
    }

    /// Takes every criterion of the advancement away.
    ///
    /// # Errors
    ///
    /// As [`Ctx::advancement`].
    pub fn revoke_advancement(&mut self, player: PlayerHandle, id: &str) -> Result<(), Error> {
        Ok(write::revoke(player.to_wit(), id, "")?)
    }

    /// Takes one criterion away.
    ///
    /// # Errors
    ///
    /// As [`Ctx::advancement`], or no such criterion.
    pub fn revoke_criterion(
        &mut self,
        player: PlayerHandle,
        id: &str,
        criterion: &str,
    ) -> Result<(), Error> {
        Ok(write::revoke(player.to_wit(), id, criterion)?)
    }

    /// Unlocks the recipe `id` in the player's recipe book, or every one for `*`. The
    /// client shows it with a toast, as vanilla's `recipe give` does.
    ///
    /// # Errors
    ///
    /// A stale handle, a recipe that the book does not show, or the permission is missing.
    pub fn give_recipe(&mut self, player: PlayerHandle, id: &str) -> Result<(), Error> {
        Ok(write::give_recipe(player.to_wit(), id)?)
    }

    /// Locks the recipe `id` again, or every one for `*`, as vanilla's `recipe take` does.
    ///
    /// # Errors
    ///
    /// As [`Ctx::give_recipe`].
    pub fn take_recipe(&mut self, player: PlayerHandle, id: &str) -> Result<(), Error> {
        Ok(write::take_recipe(player.to_wit(), id)?)
    }

    /// How many recipes [`Ctx::give_recipe`] would unlock now, which the answer of `/recipe
    /// give` says. Ask before the call: a change applies after the handler.
    ///
    /// # Errors
    ///
    /// As [`Ctx::give_recipe`].
    pub fn recipes_to_give(&self, player: PlayerHandle, id: &str) -> Result<u32, Error> {
        Ok(read::recipe_changes(player.to_wit(), id, true)?)
    }

    /// How many recipes [`Ctx::take_recipe`] would lock now.
    ///
    /// # Errors
    ///
    /// As [`Ctx::give_recipe`].
    pub fn recipes_to_take(&self, player: PlayerHandle, id: &str) -> Result<u32, Error> {
        Ok(read::recipe_changes(player.to_wit(), id, false)?)
    }

    /// Raises the `minecraft:used_ender_eye` trigger for a player whose eye of ender flies
    /// towards `target`, such as the stronghold that [`Ctx::locate_structure`] found. A
    /// criterion measures its `distance` on the ground from the player to `target`. The
    /// height of `target` does not count.
    ///
    /// # Errors
    ///
    /// A stale handle, or the permission is missing.
    pub fn raise_used_ender_eye(
        &mut self,
        player: PlayerHandle,
        target: BlockPos,
    ) -> Result<(), Error> {
        Ok(write::used_ender_eye(player.to_wit(), target.x, target.z)?)
    }

    /// Raises the `minecraft:player_sheared_equipment` trigger. Call it when your plugin
    /// sheared `item` off a mob for a player. `mob` is the UUID of the mob in the player's
    /// world, and a criterion sees its type. Nothing happens when there is no such mob.
    ///
    /// # Errors
    ///
    /// A stale handle, no such item, or the permission is missing.
    pub fn raise_player_sheared_equipment(
        &mut self,
        player: PlayerHandle,
        mob: Uuid,
        item: &Item,
    ) -> Result<(), Error> {
        let mut stack = Vec::new();
        pack(&mut stack, 0, Some(item))?;
        Ok(write::sheared_equipment(
            player.to_wit(),
            &mob.to_string(),
            &stack,
        )?)
    }

    /// Raises the `minecraft:villager_trade` trigger for a player who got `item` in a trade
    /// that your plugin ran, such as after
    /// [`PlayerMenuTrade`](crate::events::PlayerMenuTrade). `villager` is the UUID of the
    /// entity in the player's world, whose type a criterion sees. Nothing happens when
    /// there is no such entity.
    ///
    /// # Errors
    ///
    /// A stale handle, no such item, or the permission is missing.
    pub fn raise_villager_trade(
        &mut self,
        player: PlayerHandle,
        villager: Uuid,
        item: &Item,
    ) -> Result<(), Error> {
        let mut stack = Vec::new();
        pack(&mut stack, 0, Some(item))?;
        let villager = villager.to_string();
        Ok(write::villager_trade(player.to_wit(), &villager, &stack)?)
    }

    /// Raises the `minecraft:summoned_entity` trigger. Call it for each player near a mob
    /// that your plugin built for them, such as a golem in `#[orewyn::built]`. `kind` is
    /// the type of the mob, such as `iron_golem`, which a criterion sees.
    /// [`Ctx::summon`] raises no trigger by itself.
    ///
    /// # Errors
    ///
    /// A stale handle, a `kind` that is no mob, or the permission is missing.
    pub fn raise_summoned_entity(&mut self, player: PlayerHandle, kind: &str) -> Result<(), Error> {
        Ok(write::summoned_entity(player.to_wit(), kind)?)
    }

    /// The value of a statistic.
    ///
    /// # Errors
    ///
    /// A stale handle, no such statistic, or the permission is missing.
    pub fn statistic(&self, player: PlayerHandle, kind: StatKind, key: &str) -> Result<i32, Error> {
        Ok(read::statistic(player.to_wit(), kind.name(), key)?)
    }

    /// Sets a statistic.
    ///
    /// # Errors
    ///
    /// As [`Ctx::statistic`].
    pub fn set_statistic(
        &mut self,
        player: PlayerHandle,
        kind: StatKind,
        key: &str,
        value: i32,
    ) -> Result<(), Error> {
        Ok(write::set_statistic(
            player.to_wit(),
            kind.name(),
            key,
            value,
        )?)
    }

    /// Adds to a statistic.
    ///
    /// # Errors
    ///
    /// As [`Ctx::statistic`].
    pub fn add_statistic(
        &mut self,
        player: PlayerHandle,
        kind: StatKind,
        key: &str,
        amount: i32,
    ) -> Result<(), Error> {
        Ok(write::add_statistic(
            player.to_wit(),
            kind.name(),
            key,
            amount,
        )?)
    }

    /// Shows the player a toast with the icon of the item `icon` and `title`.
    ///
    /// # Errors
    ///
    /// A stale handle, no such item, a title over 256 bytes, or the permission is
    /// missing.
    pub fn show_toast(
        &mut self,
        player: PlayerHandle,
        icon: &str,
        title: &str,
        frame: Frame,
    ) -> Result<(), Error> {
        let frame = match frame {
            Frame::Task => "task",
            Frame::Goal => "goal",
            Frame::Challenge => "challenge",
        };
        Ok(write::toast(player.to_wit(), icon, title, frame)?)
    }
}
