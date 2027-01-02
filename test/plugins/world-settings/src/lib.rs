//! For the test of the world settings: `test:settings` does one step for each player that
//! joins, and `test:settings-watch` tells the first player what changed. A failed step is
//! told to the player.
#![no_std]
extern crate alloc;

use alloc::format;

use orewyn::prelude::*;
use orewyn::world_settings::WeatherTimers;

const MATCH: &str = "test:match";

#[orewyn::plugin(id = "test:settings")]
#[derive(Default)]
struct Settings {
    joined: u32,
    runs: bool,
}

/// Makes a match world with settings of its own and sends the player there.
fn create(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.create_world(MATCH, "0.5 70 0.5")?;
    ctx.set_world_time(world, 6000)?;
    ctx.set_game_rule(world, "advance_time", false)?;
    ctx.set_difficulty(world, Difficulty::Hard)?;
    ctx.set_world_weather(world, orewyn::display::Weather::Rain, 1000)?;
    ctx.set_border_center(world, [8.0, 0.0, -8.0])?;
    ctx.set_border_size(world, 100.0, 0)?;
    ctx.set_border_size(world, 20.0, 12_000)?;
    ctx.set_border_harm(
        world,
        BorderHarm {
            damage_per_block: 1.0,
            safe_zone: 2.0,
            warning_blocks: 3,
            warning_ticks: 40,
        },
    )?;
    ctx.set_world_spawn(world, "4.5 70 4.5", Rotation::new(90.0, 15.0))?;
    ctx.move_player(player, world)
}

/// Tells what the match world has, and what a wrong value answers.
fn read(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world(MATCH)?;
    let border = ctx.world_border(world)?;
    let text = format!(
        "read {} {:?} {:?} {} {} {} {}",
        ctx.world_time(world)?,
        ctx.weather(world)?,
        ctx.difficulty(world)?,
        ctx.game_rule(world, "advance_time")?,
        border.center.z,
        border.target_size,
        border.harm.warning_ticks,
    );
    ctx.tell(player, &text)?;
    ctx.set_default_game_mode(GameMode::Creative)?;
    for refused in [
        ctx.set_game_rule(world, "advance_time", 3),
        ctx.set_border_size(world, 0.0, 0),
    ] {
        if let Err(e) = refused {
            ctx.tell(player, &format!("refused: {e}"))?;
        }
    }
    Ok(())
}

#[orewyn::handlers(id = "test:settings")]
impl Settings {
    #[orewyn::tick]
    fn run_day(&mut self, ctx: &mut Ctx) {
        if self.runs {
            let _ = ctx
                .world("orewyn:world")
                .and_then(|w| ctx.run_world_time(w));
        }
    }

    /// `clock pause|resume|run|stand|read|<rate>` changes or reads the clock of the default
    /// world.
    #[orewyn::command("clock <what:word>", needs_player)]
    fn clock(&mut self, ctx: &mut Ctx, _: &Command, what: &str) -> Result<String, Error> {
        let world = ctx.world("orewyn:world")?;
        match what {
            "pause" => ctx.set_world_clock_paused(world, true)?,
            "resume" => ctx.set_world_clock_paused(world, false)?,
            "run" => self.runs = true,
            "stand" => self.runs = false,
            "read" => {
                let clock = ctx.world_clock(world)?;
                return Ok(format!("clock {} {}", clock.rate, clock.paused));
            }
            rate => {
                let rate = rate.parse().map_err(|_| Error::new("not a rate"))?;
                ctx.set_world_clock_rate(world, rate)?;
            }
        }
        Ok(format!("done {what}"))
    }

    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !event.other_world.is_empty() {
            return;
        }
        self.joined += 1;
        let done = match self.joined {
            2 => read(ctx, event.player),
            3 => ctx.world(MATCH).and_then(|w| ctx.unload_world(w)),
            _ => create(ctx, event.player),
        };
        if let Err(e) = done {
            let _ = ctx.tell(event.player, &format!("failed: {e}"));
        }
    }
}

#[orewyn::plugin(id = "test:settings-watch")]
#[derive(Default)]
struct Watch {
    first: Option<PlayerHandle>,
}

#[orewyn::handlers(id = "test:settings-watch")]
impl Watch {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, _: &mut Ctx, event: &WorldEvent) {
        self.first.get_or_insert(event.player);
    }

    /// Says the local difficulty of the spawn chunk of the sender's world.
    #[orewyn::command("localdifficulty", needs_player)]
    fn local(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<String, Error> {
        let world = ctx.world_of(cmd.player()?)?;
        Ok(format!(
            "local {:.6}",
            ctx.local_difficulty(world, BlockPos::new(0, 0, 0))?
        ))
    }

    /// `timers read|write` reads or sets the weather timers of the default world.
    #[orewyn::command("timers <what:word>", needs_player)]
    fn timers(&mut self, ctx: &mut Ctx, _: &Command, what: &str) -> Result<String, Error> {
        let world = ctx.world("orewyn:world")?;
        if what == "write" {
            let timers = WeatherTimers {
                clear_weather_time: 0,
                rain_time: 500,
                thunder_time: 700,
                raining: true,
                thundering: false,
            };
            ctx.set_world_weather_timers(world, timers)?;
            return Ok("wrote".into());
        }
        let t = ctx.weather_timers(world)?;
        Ok(format!(
            "timers {} {} {} {} {}",
            t.clear_weather_time, t.rain_time, t.thunder_time, t.raining, t.thundering
        ))
    }

    /// Says which world the config makes the default one.
    #[orewyn::command("defaultworld", needs_player)]
    fn default_world(&mut self, ctx: &mut Ctx, _: &Command) -> Result<String, Error> {
        Ok(format!("default {}", ctx.default_world()?))
    }

    #[orewyn::on_world("orewyn:world/settings-changed")]
    fn changed(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if let (Some(player), Some(setting)) = (self.first, event.setting()) {
            let _ = ctx.tell(player, &format!("changed {} {setting:?}", event.world));
        }
    }
}

orewyn::export!(Settings, Watch);
