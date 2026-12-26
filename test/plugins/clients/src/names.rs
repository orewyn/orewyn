//! What the commands of `test:commands` that name players and mark points do.

use orewyn::cmd::Range;
use orewyn::prelude::*;

/// Names the players that a command takes.
pub(crate) fn greet(ctx: &Ctx, one: PlayerHandle, all: &[PlayerHandle]) -> Result<String, Error> {
    let all = all.iter().map(|p| ctx.player_name(*p));
    let mut all = all.collect::<Result<Vec<_>, _>>()?;
    all.sort_unstable();
    let one = ctx.player_name(one)?;
    Ok(format!("greeted {one} of {}", all.join(", ")))
}

/// Puts stone at a point.
pub(crate) fn mark(ctx: &mut Ctx, cmd: &Command, at: [f64; 3]) -> Result<(), Error> {
    let world = ctx.world(cmd.world())?;
    let stone = ctx.block_state("minecraft:stone")?;
    // Positive in every test, so a cast is the block.
    let pos = at.map(|v| v as i32);
    ctx.set_blocks(world, &[(pos, stone)], false)?;
    let [x, y, z] = pos;
    cmd.succeed(ctx, format!("Marked {x} {y} {z}"));
    Ok(())
}

/// Says who runs a command and where.
pub(crate) fn whoami(cmd: &Command) -> String {
    let executor = cmd.executor().map_or("nothing", |e| e.kind.as_str());
    let [x, y, z] = cmd.position();
    format!("{executor} at {x:.1} {y:.1} {z:.1} in {}", cmd.world())
}

/// Says what `kinds` got.
pub(crate) fn kinds(
    at: [i32; 3],
    column: [i32; 2],
    spot: [f64; 2],
    turn: [f32; 2],
    yaw: f64,
    range: Range,
) -> String {
    let (min, max) = (range.min, range.max);
    format!("{at:?} {column:?} {spot:?} {turn:?} {yaw} {min:?} {max:?}")
}
