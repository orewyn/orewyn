//! For the test of the tick controls: one command for each, and one that tells what the
//! instance is set to.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:ticks")]
#[derive(Default)]
struct Ticks;

#[orewyn::handlers(id = "test:ticks")]
impl Ticks {
    #[orewyn::command("hold")]
    fn hold(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.set_frozen(true)
    }

    #[orewyn::command("release")]
    fn release(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.set_frozen(false)
    }

    #[orewyn::command("walk <ticks:int>")]
    fn walk(&mut self, ctx: &mut Ctx, _cmd: &Command, ticks: i32) -> Result<(), Error> {
        ctx.step_ticks(ticks.unsigned_abs())
    }

    #[orewyn::command("dash <ticks:int>")]
    fn dash(&mut self, ctx: &mut Ctx, _cmd: &Command, ticks: i32) -> Result<(), Error> {
        ctx.sprint_ticks(ticks.unsigned_abs())
    }

    #[orewyn::command("pace <rate:int>")]
    fn pace(&mut self, ctx: &mut Ctx, _cmd: &Command, rate: i32) -> Result<String, Error> {
        #[allow(clippy::cast_precision_loss, reason = "a test types small rates")]
        match ctx.set_tick_rate(rate as f32) {
            Ok(()) => Ok("paced".into()),
            Err(e) => Ok(format!("refused: {e}")),
        }
    }

    /// The game time of the player's world and how the ticks are set.
    #[orewyn::command("ticking", needs_player)]
    fn ticking(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<String, Error> {
        let world = ctx.world(cmd.world())?;
        let time = ctx.game_time(world)?;
        let set = ctx.ticking()?;
        Ok(format!(
            "ticking {time} {} {} {} {}",
            set.rate, set.frozen, set.step_left, set.sprint_left
        ))
    }
}

