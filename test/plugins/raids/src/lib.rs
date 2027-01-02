//! `test:raids` tells the advancements of the player who picks a hotbar slot: 1 of a won
//! raid, 2 of a killed captain, 3 of a bee nest that the tool in slot 1 broke with 3 bees in
//! it, 4 of a crafter that made a crafter, and 5 of a cure of the zombie villager near it.
//! A catalyst blooms where each mob that a player kills dies.
#![no_std]
extern crate alloc;

use orewyn::Uuid;
use orewyn::events::{EntityDeath, PlayerHeldSlot, Reaction};
use orewyn::prelude::*;

/// The inventory slot of the first place of the hotbar.
const TOOL: u8 = 36;

/// The UUID of the mob of the type `kind` near the player.
fn near(ctx: &Ctx, player: PlayerHandle, kind: &str) -> Result<Option<Uuid>, Error> {
    let world = ctx.world_of(player)?;
    // The spawn of the test world, where the player stands.
    let mobs = ctx.mobs_near(world, [0.5, 63.0, 0.5], 16.0)?;
    Ok(mobs.iter().find(|m| m.kind == kind).map(|m| m.uuid))
}

fn act(ctx: &mut Ctx, player: PlayerHandle, slot: u8) -> Result<(), Error> {
    match slot {
        1 => ctx.raise_hero_of_the_village(player),
        2 => ctx.raise_voluntary_exile(player),
        3 => {
            let inventory = ctx.inventory(player)?;
            let tool = inventory.iter().find(|(at, _)| *at == TOOL);
            let tool = tool.map(|(_, item)| item);
            ctx.raise_bee_nest_destroyed(player, "minecraft:bee_nest", tool, 3)
        }
        4 => {
            let planks = Item::new("minecraft:oak_planks");
            ctx.raise_crafter_recipe_crafted(player, "minecraft:crafter", &[planks])
        }
        5 => {
            let zombie = near(ctx, player, "zombie_villager")?;
            let villager = near(ctx, player, "villager")?;
            let (Some(zombie), Some(villager)) = (zombie, villager) else {
                return Ok(());
            };
            ctx.raise_cured_zombie_villager(player, zombie, villager)
        }
        _ => Ok(()),
    }
}

#[orewyn::plugin(id = "test:raids")]
#[derive(Default)]
struct Raids;

#[orewyn::handlers(id = "test:raids")]
impl Raids {
    #[orewyn::react("orewyn:player/held-slot")]
    fn picked(&mut self, ctx: &mut Ctx, event: &Reaction<'_, PlayerHeldSlot>) {
        let picked = event.event;
        if let Err(e) = act(ctx, picked.player, picked.slot) {
            ctx.warn(e.message());
        }
    }

    #[orewyn::react("orewyn:world/entity-death")]
    fn died(&mut self, ctx: &mut Ctx, event: &Reaction<'_, EntityDeath>) {
        let Some(killer) = event.event.killer else {
            return;
        };
        let mob = event.event.entity.uuid;
        if let Err(e) = ctx.raise_kill_mob_near_sculk_catalyst(killer, mob) {
            ctx.warn(e.message());
        }
    }
}
