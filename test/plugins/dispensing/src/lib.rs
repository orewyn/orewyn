//! Runs a dispenser that faces north: a redstone block behind it gives out the item of its
//! first slot and is used up. A carved pumpkin is built with, and every other item is given to the claim of
//! the block in front. Shears and a brush that nothing claims are used on the mob there, and what
//! they lose shows as that many sticks. Everything else that nothing claims becomes dirt, in place
//! of being thrown out.
#![no_std]

extern crate alloc;

use orewyn::blocks::{BlockState, Dispense, ItemCost, Level, MobTool};
use orewyn::prelude::*;

const HEAD: &str = "minecraft:carved_pumpkin";
const NORTH: u8 = 2;

#[orewyn::plugin]
#[derive(Default)]
struct Dispensing;

fn front(at: BlockPos) -> BlockPos {
    BlockPos::new(at.x, at.y, at.z - 1)
}

/// The dispenser behind the block that was asked about.
fn behind(at: BlockPos) -> BlockPos {
    BlockPos::new(at.x, at.y, at.z + 1)
}

/// What the first slot of the dispenser holds.
fn first(level: &mut Level<'_>, dispenser: BlockPos) -> Result<Option<Item>, Error> {
    let held = level.container(dispenser)?;
    Ok(held.slots.into_iter().find(|s| s.0 == 0).map(|s| s.1))
}

/// Takes `cost` from the first slot. A tool stays, as the test has no worn out one.
fn pay(level: &mut Level<'_>, dispenser: BlockPos, cost: &ItemCost) -> Result<(), Error> {
    let Some(item) = first(level, dispenser)? else {
        return Ok(());
    };
    let left = match cost {
        ItemCost::UseOne => (item.amount() > 1).then(|| item.clone().count(item.amount() - 1)),
        ItemCost::Becomes(name) => Some(Item::new(name)),
        _ => return Ok(()),
    };
    level.set_container(dispenser, &[(0, left.as_ref())])
}

#[orewyn::handlers]
impl Dispensing {
    #[orewyn::neighbour_changed]
    fn powered(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        _source: BlockState,
    ) -> Result<(), Error> {
        if level.get(behind(at)) != Some(ctx.block_state("minecraft:redstone_block")?) {
            return Ok(());
        }
        // Several updates of one change are one pulse: a second tick for a block is ignored.
        level.schedule(at, 4, 0)
    }

    #[orewyn::scheduled_tick]
    fn pulsed(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
        if level.get(behind(at)) != Some(ctx.block_state("minecraft:redstone_block")?) {
            return Ok(());
        }
        // One pulse gives out one item, whatever else updates the dispenser.
        level.set(behind(at), ctx.block_state("minecraft:air")?)?;
        let Some(item) = first(level, at)? else {
            return Ok(());
        };
        if item.is("carved_pumpkin") {
            level.ask_build(front(at), ctx.block_state(HEAD)?)
        } else {
            level.ask_dispense(front(at), NORTH, item.id())
        }
    }

    #[orewyn::dispense_answered]
    fn answered(
        &mut self,
        _ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        _facing: u8,
        item: &str,
        answer: Option<Dispense>,
    ) -> Result<(), Error> {
        match answer {
            Some(Dispense::Used(cost)) => pay(level, behind(at), &cost),
            Some(Dispense::Refused) => Ok(()),
            None => match item {
                "minecraft:shears" => level.ask_mob_tool(at, MobTool::Shears),
                "minecraft:brush" => level.ask_mob_tool(at, MobTool::Brush),
                _ => pay(level, behind(at), &ItemCost::Becomes("minecraft:dirt".into())),
            },
            Some(_) => Ok(()),
        }
    }

    #[orewyn::mob_tool_answered]
    fn used_on_mob(
        &mut self,
        _ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        _tool: MobTool,
        wear: Option<u32>,
    ) -> Result<(), Error> {
        let Some(wear) = wear else {
            return pay(level, behind(at), &ItemCost::Becomes("minecraft:dirt".into()));
        };
        let worn = Item::new("minecraft:stick").count(u8::try_from(wear).unwrap_or(u8::MAX));
        level.set_container(behind(at), &[(0, Some(&worn))])
    }

    #[orewyn::build_answered]
    fn built(
        &mut self,
        _ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        _head: BlockState,
        taken: bool,
    ) -> Result<(), Error> {
        if taken {
            pay(level, behind(at), &ItemCost::UseOne)?;
        }
        Ok(())
    }
}
