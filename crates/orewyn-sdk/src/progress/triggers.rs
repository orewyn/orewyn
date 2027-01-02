//! The methods of `Ctx` that tell a player's advancements of what a plugin did.

use alloc::string::ToString;
use alloc::vec::Vec;

use crate::BlockPos;
use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::items::Item;
use crate::items::pack;
use crate::world::host::progress::write;

/// `item` as the contract takes one stack.
fn packed(item: &Item) -> Result<Vec<u8>, Error> {
    let mut stack = Vec::new();
    pack(&mut stack, 0, Some(item))?;
    Ok(stack)
}

impl Ctx {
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

    /// Raises the `minecraft:player_generates_container_loot` trigger. Call it when your
    /// plugin rolled the loot table `table` for a player, such as for a brushed suspicious
    /// block. [`Ctx::fill_loot`] with an opener raises it by itself.
    ///
    /// # Errors
    ///
    /// A stale handle, or the permission is missing.
    pub fn raise_player_generates_container_loot(
        &mut self,
        player: PlayerHandle,
        table: &str,
    ) -> Result<(), Error> {
        Ok(write::container_loot_generated(player.to_wit(), table)?)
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
        let stack = packed(item)?;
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
        let stack = packed(item)?;
        let villager = villager.to_string();
        Ok(write::villager_trade(player.to_wit(), &villager, &stack)?)
    }

    /// Raises the `minecraft:summoned_entity` trigger. Call it for each player near a mob
    /// that your plugin built, such as a golem in `#[orewyn::built]`. A criterion sees its
    /// `kind`, such as `iron_golem`. [`Ctx::summon`] raises no trigger by itself.
    ///
    /// # Errors
    ///
    /// A stale handle, a `kind` that is no mob, or the permission is missing.
    pub fn raise_summoned_entity(&mut self, player: PlayerHandle, kind: &str) -> Result<(), Error> {
        Ok(write::summoned_entity(player.to_wit(), kind)?)
    }

    /// Raises the `minecraft:player_interacted_with_entity` trigger. Call it when your
    /// plugin answered a player's use of `item` on a mob. `mob` is its UUID, and `item`
    /// the stack as it was before the use. A criterion sees the mob: its type, whether
    /// it is a baby, its variant and what it wears. Nothing happens when there is no such
    /// mob in the player's world.
    ///
    /// # Errors
    ///
    /// A stale handle, no such item, or the permission is missing.
    pub fn raise_player_interacted_with_entity(
        &mut self,
        player: PlayerHandle,
        mob: Uuid,
        item: &Item,
    ) -> Result<(), Error> {
        let stack = packed(item)?;
        let mob = mob.to_string();
        Ok(write::interacted_with_entity(
            player.to_wit(),
            &mob,
            &stack,
        )?)
    }

    /// Raises the `minecraft:thrown_item_picked_up_by_entity` trigger for the player who
    /// threw `item`, when a mob of your plugin picked it up. `mob` is the UUID of
    /// that mob. A criterion sees it as [`Ctx::raise_player_interacted_with_entity`] says.
    ///
    /// # Errors
    ///
    /// A stale handle, no such item, or the permission is missing.
    pub fn raise_thrown_item_picked_up_by_entity(
        &mut self,
        player: PlayerHandle,
        mob: Uuid,
        item: &Item,
    ) -> Result<(), Error> {
        let stack = packed(item)?;
        let mob = mob.to_string();
        Ok(write::thrown_item_picked_up_by_entity(
            player.to_wit(),
            &mob,
            &stack,
        )?)
    }

    /// Raises the `minecraft:thrown_item_picked_up_by_player` trigger for a player who
    /// picked up `item`, which a mob of your plugin threw to them. `mob` is the UUID of
    /// that mob. A criterion sees it as [`Ctx::raise_player_interacted_with_entity`] says.
    ///
    /// # Errors
    ///
    /// A stale handle, no such item, or the permission is missing.
    pub fn raise_thrown_item_picked_up_by_player(
        &mut self,
        player: PlayerHandle,
        mob: Uuid,
        item: &Item,
    ) -> Result<(), Error> {
        let stack = packed(item)?;
        let mob = mob.to_string();
        Ok(write::thrown_item_picked_up_by_player(
            player.to_wit(),
            &mob,
            &stack,
        )?)
    }

    /// Raises the `minecraft:allay_drop_item_on_block` trigger. Call it when an allay of
    /// your plugin dropped `item` of a player at the block at `pos`, such as a note block. A
    /// criterion sees the block, and the item as its tool. Nothing happens when the block
    /// is not loaded.
    ///
    /// # Errors
    ///
    /// A stale handle, no such item, or the permission is missing.
    pub fn raise_allay_drop_item_on_block(
        &mut self,
        player: PlayerHandle,
        pos: BlockPos,
        item: &Item,
    ) -> Result<(), Error> {
        let stack = packed(item)?;
        Ok(write::allay_drop_item_on_block(
            player.to_wit(),
            pos.x,
            pos.y,
            pos.z,
            &stack,
        )?)
    }
}
