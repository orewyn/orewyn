//! For the test of backups, pregeneration and the profiler: one command for each call.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;

use orewyn::prelude::*;

const WORLD: &str = "orewyn:world";

/// What a command answers: the call went through, or why not.
fn said(done: Result<(), Error>) -> Result<String, Error> {
    Ok(done.map_or_else(|why| format!("refused: {why}"), |()| "asked".into()))
}

#[orewyn::plugin(id = "test:operations")]
#[derive(Default)]
struct Operations;

#[orewyn::handlers(id = "test:operations")]
impl Operations {
    #[orewyn::command("copy")]
    fn copy(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        said(ctx.start_backup())
    }

    #[orewyn::command("copies")]
    fn copies(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        let status = ctx.backups()?;
        let last = status.last.map_or_else(
            || "none".into(),
            |done| done.unwrap_or_else(|why| format!("failed {why}")),
        );
        Ok(format!(
            "copies {} {last} [{}]",
            status.ended,
            status.names.join(",")
        ))
    }

    #[orewyn::command("generate <radius:int>")]
    fn generate(&mut self, ctx: &mut Ctx, _cmd: &Command, radius: i32) -> Result<String, Error> {
        said(ctx.start_pregeneration_around(WORLD, 0.0, 0.0, radius.unsigned_abs()))
    }

    #[orewyn::command("suspend")]
    fn suspend(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        said(ctx.pause_pregeneration(WORLD))
    }

    #[orewyn::command("carry")]
    fn carry(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        said(ctx.resume_pregeneration(WORLD))
    }

    #[orewyn::command("drop")]
    fn cancel(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        said(ctx.cancel_pregeneration(WORLD))
    }

    #[orewyn::command("progress")]
    fn progress(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        let runs = ctx.pregeneration_runs()?;
        Ok(runs.first().map_or_else(
            || "progress none".into(),
            |run| format!("progress {} of {} {}", run.done, run.total, run.paused),
        ))
    }

    #[orewyn::command("measure")]
    fn measure(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        said(ctx.start_profiler())
    }

    #[orewyn::command("enough")]
    fn enough(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        said(ctx.stop_profiler())
    }

    #[orewyn::command("costs")]
    fn costs(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        Ok(ctx.profiler_report()?.map_or_else(
            || "costs none".into(),
            |report| {
                let plugins = report.rows.iter().map(|row| row.plugin.as_str());
                let plugins: alloc::vec::Vec<&str> = plugins.collect();
                format!("costs {} {}", report.ticks > 0, plugins.join(","))
            },
        ))
    }
}
