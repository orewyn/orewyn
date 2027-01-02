//! The methods of `Ctx` that tell advancements of what only a plugin ran.

use alloc::string::ToString;
use alloc::vec::Vec;

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::items::Item;
use crate::items::pack;
use crate::world::host::progress::write;

impl Ctx {
    /// Raises the `minecraft:hero_of_the_village` trigger. Call it for each hero when your
    /// plugin's raid is won.
    ///
    /// # Errors
    ///
    /// A stale handle, or the permission is missing.
    pub fn raise_hero_of_the_village(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(write::hero_of_the_village(player.to_wit())?)
    }

    /// Raises the `minecraft:voluntary_exile` trigger. Call it when a player kills the
    /// captain of your plugin's raiders.
    ///
    /// # Errors
    ///
    /// A stale handle, or the permission is missing.
    pub fn raise_voluntary_exile(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(write::voluntary_exile(player.to_wit())?)
    }

    /// Raises the `minecraft:cured_zombie_villager` trigger. `zombie` and `villager` are the
    /// UUIDs of the two entities in the player's world, so call it before your plugin
    /// removes the zombie. Nothing happens when either is missing.
    ///
    /// # Errors
    ///
    /// A stale handle, or the permission is missing.
    pub fn raise_cured_zombie_villager(
        &mut self,
        player: PlayerHandle,
        zombie: Uuid,
        villager: Uuid,
    ) -> Result<(), Error> {
        let (zombie, villager) = (zombie.to_string(), villager.to_string());
        Ok(write::cured_zombie_villager(
            player.to_wit(),
            &zombie,
            &villager,
        )?)
    }

    /// Raises the `minecraft:bee_nest_destroyed` trigger. `state` is the nest or hive as it
    /// was, such as `minecraft:bee_nest`, `tool` what broke it, and `bees` how many were
    /// inside.
    ///
    /// # Errors
    ///
    /// A stale handle, no such block state or item, or the permission is missing.
    pub fn raise_bee_nest_destroyed(
        &mut self,
        player: PlayerHandle,
        state: &str,
        tool: Option<&Item>,
        bees: u32,
    ) -> Result<(), Error> {
        let mut stack = Vec::new();
        if let Some(tool) = tool {
            pack(&mut stack, 0, Some(tool))?;
        }
        Ok(write::bee_nest_destroyed(
            player.to_wit(),
            state,
            &stack,
            bees,
        )?)
    }

    /// Raises the `minecraft:kill_mob_near_sculk_catalyst` trigger. Call it when your
    /// plugin's catalyst blooms where the mob `mob` died, within a second of the death. A
    /// criterion sees the mob and the blow that killed it. Nothing happens unless a player
    /// killed the mob.
    ///
    /// # Errors
    ///
    /// A stale handle, or the permission is missing.
    pub fn raise_kill_mob_near_sculk_catalyst(
        &mut self,
        player: PlayerHandle,
        mob: Uuid,
    ) -> Result<(), Error> {
        Ok(write::kill_mob_near_sculk_catalyst(
            player.to_wit(),
            &mob.to_string(),
        )?)
    }

    /// Raises the `minecraft:crafter_recipe_crafted` trigger. Call it for each player near a
    /// crafter that your plugin ran, with the ID of the recipe and what it was made of.
    ///
    /// # Errors
    ///
    /// A stale handle, no such item, over 9 stacks, or the permission is missing.
    pub fn raise_crafter_recipe_crafted(
        &mut self,
        player: PlayerHandle,
        recipe: &str,
        ingredients: &[Item],
    ) -> Result<(), Error> {
        let mut stacks = Vec::new();
        for (slot, item) in (0..).zip(ingredients) {
            pack(&mut stacks, slot, Some(item))?;
        }
        Ok(write::crafter_recipe_crafted(
            player.to_wit(),
            recipe,
            &stacks,
        )?)
    }
}
