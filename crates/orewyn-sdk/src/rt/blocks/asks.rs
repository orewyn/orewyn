//! `dispense-answered`, `build-answered` and `mob-tool-answered` of the behaviour export.

use alloc::string::String;

use super::{pos, with_level};
use crate::blocks::{BlockState, Dispense, ItemCost, MobTool};
use crate::world::exports::orewyn::block::behaviour::{
    DispenseAnswer as WitDispense, ItemCost as WitCost,
};
use crate::world::host::types::handles::WorldHandle as WitWorld;

/// `dispense-answered` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn dispense_answered(
    world: WitWorld,
    seed: u64,
    (at, facing, item): (u64, u8, &str),
    answer: Option<WitDispense>,
) -> Result<(), String> {
    let answer = answer.map(|answer| match answer {
        WitDispense::Used(cost) => Dispense::Used(match cost {
            WitCost::Keep => ItemCost::Keep,
            WitCost::UseOne => ItemCost::UseOne,
            WitCost::Damage(by) => ItemCost::Damage(by),
            WitCost::Becomes(item) => ItemCost::Becomes(item),
        }),
        WitDispense::Refused => Dispense::Refused,
    });
    with_level(world, seed, |inst, ctx, level| {
        inst.dispense_answered(ctx, level, pos(at), facing, item, answer);
    })
}

/// `build-answered` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn build_answered(
    world: WitWorld,
    seed: u64,
    at: u64,
    head: u32,
    taken: bool,
) -> Result<(), String> {
    with_level(world, seed, |inst, ctx, level| {
        inst.build_answered(ctx, level, pos(at), BlockState(head), taken);
    })
}

/// `mob-tool-answered` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn mob_tool_answered(
    world: WitWorld,
    seed: u64,
    at: u64,
    brush: bool,
    wear: Option<u32>,
) -> Result<(), String> {
    let tool = if brush {
        MobTool::Brush
    } else {
        MobTool::Shears
    };
    with_level(world, seed, |inst, ctx, level| {
        inst.mob_tool_answered(ctx, level, pos(at), tool, wear);
    })
}
