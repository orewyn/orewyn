//! The test plugin of sleep, respawn points and the day clock: `/nap` puts the sender to
//! bed and gets it up, sets and reads its respawn point, and tells of its world.
#![no_std]

use orewyn::prelude::*;

/// The foot of the bed that the tests lay, so that the head is found from it.
const BED: BlockPos = BlockPos { x: 1, y: 63, z: 0 };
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

fn point(ctx: &mut Ctx, player: PlayerHandle) -> Result<String, Error> {
    Ok(match ctx.respawn_point(player)? {
        Some(p) => format!(
            "point {} {} {} {} yaw {} forced {}",
            p.world, p.block.x, p.block.y, p.block.z, p.yaw, p.forced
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

#[orewyn::handlers(id = "test:napper")]
impl Napper {
    #[orewyn::command("nap <what:word>", needs_player)]
    fn nap(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<String, Error> {
        let player = cmd.player()?;
        match what {
            "sleep" => ctx.sleep(player, BED)?,
            "wake" => ctx.wake(player)?,
            "bed" => return bed(ctx, player),
            "set" => {
                let world = ctx.world("orewyn:world")?;
                ctx.set_respawn_point(player, world, HOME, 90.0, true)?;
            }
            "here" => {
                let world = ctx.world("orewyn:world")?;
                let yaw = ctx.rotation(player)?.yaw;
                ctx.set_respawn_point(player, world, HOME, yaw, true)?;
            }
            "die" => ctx.set_health(player, 0.0)?,
            "clear" => ctx.clear_respawn_point(player)?,
            "point" => return point(ctx, player),
            "world" => return world(ctx),
            _ => return Ok("unknown".to_string()),
        }
        Ok(format!("done {what}"))
    }
}
