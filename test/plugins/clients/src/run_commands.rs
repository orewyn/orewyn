//! What the commands of `test:commands` that run other commands do.

use orewyn::cmd::{Entity, Ran};
use orewyn::prelude::*;

/// The tag of a line whose result becomes the command's own.
const MINE: u32 = 5;

/// Runs a line as itself, and takes its result.
pub(crate) fn rerun(ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
    let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
    cmd.run(ctx, source, line, MINE)
}

/// Runs a line as itself, and wants no answer.
pub(crate) fn unanswered(ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
    let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
    cmd.run(ctx, source, line, 0)
}

/// Runs a line as each of the entities, where each stands.
pub(crate) fn each(ctx: &mut Ctx, cmd: &Command, who: &[Entity], line: &str) -> Result<(), Error> {
    let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
    for entity in who {
        let mut next = source.clone();
        next.executor = Some(entity.clone());
        next.position = entity.position;
        cmd.run(ctx, &next, line, 0)?;
    }
    Ok(())
}

/// Keeps what a line with a tag gave, and gives it to the command that waits.
pub(crate) fn answered(ctx: &mut Ctx, ran: &Ran) -> (u32, i32, bool) {
    if let Some(console) = ran.console {
        let _ = ctx.command_result(console, ran.result);
    }
    (ran.tag, ran.result, ran.success())
}
