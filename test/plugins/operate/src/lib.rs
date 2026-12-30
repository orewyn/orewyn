//! For the test of `host:instance/operate`: one command for each call. The answer of a save
//! goes to everyone.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:operate")]
#[derive(Default)]
struct Operate;

#[orewyn::handlers(id = "test:operate")]
impl Operate {
    #[orewyn::command("halt")]
    fn halt(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.stop_instance()
    }

    #[orewyn::command("store")]
    fn store(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.save_instance().map(drop)
    }

    #[orewyn::saved]
    fn stored(&mut self, ctx: &mut Ctx, reply: &Answer<()>) -> Result<(), Error> {
        ctx.send_message_for_all(format!("stored {}", reply.result.is_ok()))
    }

    #[orewyn::command("keep <on:word>")]
    fn keep(&mut self, ctx: &mut Ctx, _cmd: &Command, on: &str) -> Result<(), Error> {
        ctx.set_autosave(on == "on")
    }

    #[orewyn::command("kept")]
    fn kept(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        Ok(format!("kept {}", ctx.autosave()?))
    }

    #[orewyn::command("idle <minutes:int>")]
    fn idle(&mut self, ctx: &mut Ctx, _cmd: &Command, minutes: i32) -> Result<String, Error> {
        match ctx.set_idle_timeout(minutes.unsigned_abs()) {
            Ok(()) => Ok("idle set".into()),
            Err(e) => {
                ctx.info(&format!("idle refused: {}", e.message()));
                Ok("idle refused".into())
            }
        }
    }
}
