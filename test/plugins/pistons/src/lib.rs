//! The test plugin of moving blocks: a piston that faces east pushes the one block ahead of it
//! when a block of redstone is behind it. The block takes its block entity along. A plugin
//! that watches `orewyn:block/piston` can stop it.
#![no_std]

use orewyn::blocks::{Level, Moving, Side};
use orewyn::prelude::*;

/// Vanilla's update flags of the steps of a push.
const TO_MOVING: u32 = 324;
/// And of the place that a block left, which clients are told of.
const TO_LEFT: u32 = 82;
const TO_EXTENDED: u32 = 67;
/// The block event that extends, and the number of the side east.
const EXTEND: u8 = 0;
const EAST: u8 = 5;

#[orewyn::plugin(id = "test:pistons")]
#[derive(Default)]
struct Pistons;

fn east(at: BlockPos, blocks: i32) -> BlockPos {
    BlockPos::new(at.x + blocks, at.y, at.z)
}

fn push(ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
    let piston = level.get(at);
    let resting = ctx.block_state("minecraft:piston[facing=east,extended=false]")?;
    if piston != Some(resting) {
        return Ok(());
    }
    let (arm, to) = (east(at, 1), east(at, 2));
    let Some(pushed) = level.get(arm) else {
        return Ok(());
    };
    if !level.can_move(at, EXTEND, EAST, to)? {
        return Ok(());
    }
    level.show_event(at, resting, EXTEND, EAST)?;
    let sound = Sound::new("block.piston.extend").category(SoundCategory::Block);
    let centre = [at.x, at.y, at.z].map(|v| f64::from(v) + 0.5);
    ctx.play_sound_at(level.world(), &sound, centre)?;
    let carried = level.block_entity(arm)?;
    let holder = ctx.block_state("minecraft:moving_piston[facing=east,type=normal]")?;
    level.set_flagged(to, holder, TO_MOVING)?;
    let mut moving = Moving::new(pushed, Side::East, true);
    moving.block_entity = carried;
    level.set_moving(to, &moving)?;
    level.set_flagged(arm, ctx.block_state("minecraft:air")?, TO_LEFT)?;
    let extended = ctx.block_state("minecraft:piston[facing=east,extended=true]")?;
    level.set_flagged(at, extended, TO_EXTENDED)
}

/// Half a block further, or the end of the way.
fn advance(ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
    let Some(mut moving) = level.moving(at)? else {
        return Ok(());
    };
    moving.ticked = ctx.game_time(level.world())?;
    moving.previous = moving.progress;
    if moving.previous >= 1.0 {
        level.remove_moving(at)?;
        let state = level.shaped(at, moving.state)?;
        level.set_flagged(at, state, TO_EXTENDED)?;
        if let Some(nbt) = &moving.block_entity {
            level.set_block_entity(at, nbt)?;
        }
        return level.notify(at, state);
    }
    let progress = moving.progress + 0.5;
    level.set_moving(at, &moving)?;
    level.push_entities(at, &moving, progress.min(1.0))?;
    moving.progress = progress.min(1.0);
    level.set_moving(at, &moving)
}

#[orewyn::handlers(id = "test:pistons")]
impl Pistons {
    #[orewyn::neighbour_changed]
    fn told(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, _source: BlockState) {
        let power = ctx.block_state("minecraft:redstone_block").ok();
        if level.get(east(at, -1)) == power
            && let Err(e) = level.event(at, EXTEND, EAST)
        {
            ctx.warn(format!("could not raise the event: {e}"));
        }
    }

    #[orewyn::block_event]
    fn happened(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, _id: u8, _p: u8) {
        if let Err(e) = push(ctx, level, at) {
            ctx.warn(format!("could not push: {e}"));
        }
    }

    #[orewyn::moving_tick]
    fn moving(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        if let Err(e) = advance(ctx, level, at) {
            ctx.warn(format!("could not move: {e}"));
        }
    }
}
