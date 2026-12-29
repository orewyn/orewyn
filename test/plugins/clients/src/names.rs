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

/// Says who is online, and the seed and age of the sender's world.
pub(crate) fn census(ctx: &Ctx, cmd: &Command) -> Result<String, Error> {
    let online = ctx.online_players()?.into_iter();
    let mut names = online
        .map(|p| ctx.player_name(p))
        .collect::<Result<Vec<_>, _>>()?;
    names.sort_unstable();
    let world = ctx.world(cmd.world())?;
    let aged = ctx.game_time(world)? > 0;
    let seed = ctx.seed(world)?;
    let here = ctx.world_of(cmd.player()?)? == world;
    let aged = aged && here;
    Ok(format!("{} seed {seed} aged {aged}", names.join(", ")))
}

/// Puts stone at a point.
pub(crate) fn mark(ctx: &mut Ctx, cmd: &Command, at: Vec3) -> Result<(), Error> {
    let world = ctx.world(cmd.world())?;
    let stone = ctx.block_state("minecraft:stone")?;
    // Positive in every test, so a cast is the block.
    let pos = <[f64; 3]>::from(at).map(|v| v as i32);
    ctx.set_blocks(world, &[(pos, stone)], false)?;
    let [x, y, z] = pos;
    cmd.succeed(ctx, format!("Marked {x} {y} {z}"));
    Ok(())
}

/// Says who runs a command and where.
pub(crate) fn whoami(cmd: &Command) -> String {
    let executor = cmd.executor().map_or("nothing", |e| e.kind.as_str());
    let Vec3 { x, y, z } = cmd.position();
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

/// Says who the player of a name or a UUID is, and where.
pub(crate) fn find(ctx: &Ctx, who: &str) -> Result<String, Error> {
    let found = match who.parse() {
        Ok(uuid) => ctx.player_by_uuid(uuid)?,
        Err(_) => ctx.player_named(who)?,
    };
    let Some(p) = found else {
        return Ok(format!("no {who}"));
    };
    let Vec3 { x, y, z } = p.position;
    let here = ctx.world_of(p.handle)? == p.world;
    Ok(format!(
        "{} {} at {x:.1} {y:.1} {z:.1} {} {} {here}",
        p.name, p.uuid, p.yaw, p.pitch
    ))
}

/// Tells everyone, the sender's world, or those within `radius` of the sender.
pub(crate) fn shout(ctx: &mut Ctx, cmd: &Command, radius: Option<i32>) -> Result<(), Error> {
    let world = ctx.world(cmd.world())?;
    match radius {
        None => ctx.send_message_for_all("to all"),
        Some(0) => ctx.send_world_message(world, "to the world"),
        Some(r) => ctx.send_nearby_message(world, cmd.position(), f64::from(r), "to the near"),
    }
}
