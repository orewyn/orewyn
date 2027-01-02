//! The methods of `Ctx` for a player's progress.

use super::{Advancement, Frame, StatKind, StatisticAdd, advancement_of};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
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

    /// [`Ctx::add_statistic`] for many counters of many players in one host call, with
    /// the same result. Use it in a system that counts for every player.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn play_time(ctx: &mut Ctx, players: &[PlayerHandle]) -> Result<(), Error> {
    ///     let changes: Vec<_> = players
    ///         .iter()
    ///         .map(|&player| StatisticAdd {
    ///             player,
    ///             kind: StatKind::Custom,
    ///             key: "minecraft:play_time",
    ///             amount: 1,
    ///         })
    ///         .collect();
    ///     ctx.add_statistics(&changes)
    /// }
    /// # let _ = play_time;
    /// ```
    ///
    /// # Errors
    ///
    /// A missing permission, more than 65536 changes, or a change that
    /// [`Ctx::add_statistic`] refuses. The other changes still apply, and the message
    /// names the first refused one.
    pub fn add_statistics(&mut self, changes: &[StatisticAdd<'_>]) -> Result<(), Error> {
        Ok(write::add_statistics(&super::pack_changes(changes))?)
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
