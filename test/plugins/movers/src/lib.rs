//! Claims the hopper and the crafter. The hopper moves a few items, one in each tick, from
//! the container above to the one below, whatever runs them. The crafter crafts what its grid
//! holds into the container below. A dispenser carves a pumpkin with shears and takes a melon's
//! juice as honey with a glass bottle, and refuses glowstone. A carved pumpkin on two blocks of snow builds an allay
//! and leaves gold, in place of the snow golem of the core. Its composter takes cobblestone
//! and pumpkin pie and nothing else, two layers for each.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::vec::Vec;

use orewyn::blocks::{BlockState, Dispense, ItemCost, Level};
use orewyn::handles::PlayerHandle;
use orewyn::inventory::Container;
use orewyn::prelude::*;

/// What the hopper moves; the rest stays, which the hopper of the core would move too.
const MOVED: [&str; 5] = [
    "cobblestone",
    "pumpkin_pie",
    "music_disc_cat",
    "beef",
    // Breaks the block that it went into, in the same call.
    "music_disc_13",
];

#[orewyn::plugin]
#[derive(Default)]
struct Movers;

/// The slot of `into` that takes one more of `item`, and what it holds then.
fn room(into: &Container, item: &Item) -> Option<(u8, Item)> {
    let same = into.slots.iter().find(|(_, held)| held.id() == item.id());
    if let Some((slot, held)) = same {
        return Some((*slot, held.clone().count(held.amount() + 1)));
    }
    let free = (0..into.size).find(|slot| into.slots.iter().all(|(at, _)| at != slot))?;
    Some((free, item.clone().count(1)))
}

/// The stack with one item less, if any is left.
fn less(item: &Item) -> Option<Item> {
    (item.amount() > 1).then(|| item.clone().count(item.amount() - 1))
}

fn hop(level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
    let above = BlockPos::new(at.x, at.y + 1, at.z);
    let below = BlockPos::new(at.x, at.y - 1, at.z);
    let from = level.container(above)?;
    let fault = from.slots.iter().any(|(_, item)| item.is("bedrock"));
    assert!(!fault, "bedrock in the source is a fault");
    let Some((slot, item)) = from
        .slots
        .iter()
        .find(|(_, item)| MOVED.iter().any(|name| item.is(name)))
    else {
        return Ok(());
    };
    let Some((to, stack)) = room(&level.container(below)?, item) else {
        return Ok(());
    };
    // The destination first: where that write fails, the item stays.
    level.set_container(below, &[(to, Some(&stack))])?;
    level.set_container(above, &[(*slot, less(item).as_ref())])?;
    if item.is("music_disc_13") {
        level.destroy(below)?;
    }
    Ok(())
}

fn craft(ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
    let below = BlockPos::new(at.x, at.y - 1, at.z);
    let grid = level.container(at)?;
    let cells: Vec<Option<&Item>> = (0..grid.size)
        .map(|cell| grid.slots.iter().find(|s| s.0 == cell).map(|s| &s.1))
        .collect();
    let Some(made) = ctx.crafting_recipe(&cells)? else {
        return Ok(());
    };
    let into = level.container(below)?;
    let Some((to, _)) = room(&into, &made.becomes) else {
        return Ok(());
    };
    // One craft of each recipe: the output slot takes the whole stack.
    level.set_container(below, &[(to, Some(&made.becomes))])?;
    let used: Vec<(u8, Option<Item>)> = grid.slots.iter().map(|(c, i)| (*c, less(i))).collect();
    let used: Vec<(u8, Option<&Item>)> = used.iter().map(|(c, i)| (*c, i.as_ref())).collect();
    level.set_container(at, &used)
}

/// Tells the advancements of the players near the allay at `feet` that it was built.
fn tell_near(ctx: &mut Ctx, world: WorldHandle, feet: [f64; 3]) -> Result<(), Error> {
    for player in ctx.players_near(world, feet, 5.0)? {
        ctx.raise_summoned_entity(player.handle, "allay")?;
    }
    Ok(())
}

/// Builds the allay where the head at `at` has two blocks of snow below it or east of it;
/// whether it did, or kept the player from it.
fn allay(ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Result<bool, Error> {
    let snow = ctx.block_state("minecraft:snow_block")?;
    let down: fn(BlockPos, i32) -> BlockPos = |p, by| BlockPos::new(p.x, p.y - by, p.z);
    let east: fn(BlockPos, i32) -> BlockPos = |p, by| BlockPos::new(p.x + by, p.y, p.z);
    let laid = [down, east]
        .into_iter()
        .find(|way| (1..3).all(|by| level.get(way(at, by)) == Some(snow)));
    let Some(way) = laid else {
        return Ok(false);
    };
    // As the core: nothing is built of blocks that the player may not change.
    for by in 0..3 {
        if !level.can_change(way(at, by))? {
            return Ok(true);
        }
    }
    let air = ctx.block_state("minecraft:air")?;
    level.set(at, air)?;
    level.set(way(at, 1), air)?;
    level.set(way(at, 2), ctx.block_state("minecraft:gold_block")?)?;
    let feet = [
        f64::from(at.x) + 0.5,
        f64::from(at.y),
        f64::from(at.z) + 0.5,
    ];
    ctx.summon(level.world(), "minecraft:allay", feet, 0.0, None)?;
    // The allay stands whether or not anyone can be told of it.
    if let Err(e) = tell_near(ctx, level.world(), feet) {
        ctx.warn(e.message());
    }
    Ok(true)
}

/// Puts two more layers into the composter at `at`; whether there was room.
fn layers(ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Option<bool> {
    let state = level.get(at)?;
    for filled in 0..6 {
        let [now, next] = [filled, filled + 2]
            .map(|l| ctx.block_state(&format!("minecraft:composter[level={l}]")));
        if state == now.ok()? {
            return Some(level.set(at, next.ok()?).is_ok());
        }
    }
    Some(false)
}

#[orewyn::handlers]
impl Movers {
    #[orewyn::built]
    fn built(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        _head: BlockState,
        _player: Option<PlayerHandle>,
    ) -> bool {
        allay(ctx, level, at).unwrap_or(false)
    }

    #[orewyn::block_entity_tick]
    fn tick(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
        let Some(state) = level.get(at) else {
            return Ok(());
        };
        if ctx
            .block_state_name(state)?
            .starts_with("minecraft:crafter")
        {
            craft(ctx, level, at)
        } else {
            hop(level, at)
        }
    }

    #[orewyn::composted]
    fn composted(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        item: &str,
    ) -> bool {
        matches!(item, "minecraft:cobblestone" | "minecraft:pumpkin_pie")
            && layers(ctx, level, at).unwrap_or(false)
    }

    #[orewyn::dispensed]
    fn dispensed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        _facing: u8,
        item: &str,
    ) -> Option<Dispense> {
        let (turned, cost) = match item {
            "minecraft:glowstone" => return Some(Dispense::Refused),
            "minecraft:shears" => ("minecraft:carved_pumpkin", ItemCost::Damage(1)),
            "minecraft:glass_bottle" => (
                "minecraft:melon",
                ItemCost::Becomes("minecraft:honey_bottle".into()),
            ),
            _ => return None,
        };
        let state = ctx.block_state(turned).ok()?;
        level.set(at, state).ok()?;
        Some(Dispense::Used(cost))
    }
}
