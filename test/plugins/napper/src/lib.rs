//! The test plugin of sleep, respawn points and the day clock: `/nap` puts the sender to
//! bed and gets it up, sets and reads its respawn point, and tells of its world.
#![no_std]

use orewyn::prelude::*;

/// The foot of the bed that the tests lay, so that the head is found from it.
const BED: BlockPos = BlockPos { x: 1, y: 63, z: 0 };
/// The head of that bed, which `/nap mine` makes the respawn point.
const HEAD: BlockPos = BlockPos { x: 2, y: 63, z: 0 };
/// The foot of the bed beside a duel, where `/nap lie` puts the player.
const ASIDE: BlockPos = BlockPos { x: 2, y: 63, z: 1 };
/// Where `/nap set` puts the respawn point.
const HOME: BlockPos = BlockPos { x: 4, y: 63, z: 2 };

#[orewyn::plugin(id = "test:napper")]
#[derive(Default)]
struct Napper;

fn bed(ctx: &mut Ctx, player: PlayerHandle) -> Result<String, Error> {
    Ok(match ctx.bed(player)? {
        Some(at) => format!("bed {} {} {}", at.x, at.y, at.z),
        None => "bed none".to_string(),
    })
}

/// Lies down unless a zombie is near the bed, as a plugin that runs beds would.
fn careful(ctx: &mut Ctx, player: PlayerHandle) -> Result<String, Error> {
    let world = ctx.world("orewyn:world")?;
    let near = ctx.mobs_near(world, [2.5, 63.0, 0.5], 13.0)?;
    if near.iter().any(|mob| mob.kind == "zombie") {
        return Ok("not safe".to_string());
    }
    ctx.sleep(player, BED)?;
    Ok("lay down".to_string())
}

fn point(ctx: &mut Ctx, player: PlayerHandle) -> Result<String, Error> {
    Ok(match ctx.respawn_point(player)? {
        Some(p) => format!(
            "point {} {} {} {} yaw {} pitch {} forced {}",
            p.world, p.block.x, p.block.y, p.block.z, p.rotation.yaw, p.rotation.pitch, p.forced
        ),
        None => "point none".to_string(),
    })
}

fn world(ctx: &mut Ctx) -> Result<String, Error> {
    let world = ctx.world("orewyn:world")?;
    let dimension = ctx.dimension(world)?;
    let clock = ctx.world_clock(world)?;
    Ok(format!(
        "world {dimension} rate {} paused {}",
        clock.rate, clock.paused
    ))
}

/// A jump for each player, in one call.
fn jumps(players: &[PlayerHandle]) -> Vec<StatisticAdd<'static>> {
    players
        .iter()
        .map(|&player| StatisticAdd {
            player,
            kind: StatKind::Custom,
            key: "minecraft:jump",
            amount: 1,
        })
        .collect()
}

/// Asks about every player at once, and adds two jumps to each of them. Between the two is
/// a counter that the game does not have. Answers with each bed and sneak key, whether the
/// calls about one player say the same, and what the host refused.
fn all(ctx: &mut Ctx) -> Result<String, Error> {
    let players = ctx.online_players()?;
    let beds = ctx.beds(&players)?;
    let stances = ctx.stances(&players)?;
    let mut answer = String::from("all");
    let mut same = beds.len() == players.len() && stances.len() == players.len();
    for ((&player, bed), stance) in players.iter().zip(&beds).zip(&stances) {
        same &= ctx.bed(player)? == *bed && ctx.stance(player)? == *stance;
        let lies = if bed.is_some() { "bed" } else { "up" };
        let sneaks = if stance.sneaking { "sneaks" } else { "stands" };
        answer.push_str(&format!(" {lies}/{sneaks}"));
    }
    let mut changes = jumps(&players);
    changes.extend(players.first().map(|&player| StatisticAdd {
        player,
        kind: StatKind::Custom,
        key: "test:made_up",
        amount: 1,
    }));
    changes.extend(jumps(&players));
    let refused = ctx.add_statistics(&changes).err();
    let why = refused.as_ref().map_or("nothing", |e| e.message());
    Ok(format!("{answer} same={same} refused: {why}"))
}

/// What a hand may change: near the spawn, beside it, and out of reach.
fn may(ctx: &mut Ctx, player: PlayerHandle) -> Result<String, Error> {
    let mut answers = String::from("may");
    for x in [1, 3, 20] {
        let may = ctx.can_build(player, BlockPos { x, y: 63, z: 0 })?;
        answers.push_str(if may { " yes" } else { " no" });
    }
    Ok(answers)
}

#[orewyn::handlers(id = "test:napper")]
impl Napper {
    #[orewyn::command("nap <what:word>", needs_player)]
    fn nap(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<String, Error> {
        let player = cmd.player()?;
        match what {
            "sleep" => ctx.sleep(player, BED)?,
            "lie" => ctx.sleep(player, ASIDE)?,
            "careful" => return careful(ctx, player),
            "may" => return may(ctx, player),
            "wake" => ctx.wake(player)?,
            "bed" => return bed(ctx, player),
            "set" => {
                let world = ctx.world("orewyn:world")?;
                let rotation = Rotation {
                    yaw: 90.0,
                    pitch: 0.0,
                };
                ctx.set_respawn_point(player, world, HOME, rotation, true)?;
            }
            "here" => {
                let world = ctx.world("orewyn:world")?;
                let rotation = ctx.rotation(player)?;
                ctx.set_respawn_point(player, world, HOME, rotation, true)?;
            }
            "mine" => {
                let world = ctx.world("orewyn:world")?;
                let rotation = ctx.rotation(player)?;
                ctx.set_respawn_point(player, world, HEAD, rotation, false)?;
            }
            "die" => ctx.set_health(player, 0.0)?,
            "clear" => ctx.clear_respawn_point(player)?,
            "point" => return point(ctx, player),
            "all" => return all(ctx),
            "jumps" => {
                let jumps = ctx.statistic(player, StatKind::Custom, "minecraft:jump")?;
                return Ok(format!("jumps {jumps}"));
            }
            "world" => return world(ctx),
            _ => return Ok("unknown".to_string()),
        }
        Ok(format!("done {what}"))
    }
}
