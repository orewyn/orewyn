//! The one call of a job copy ([`crate::jobs`]).

use alloc::string::ToString;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::rt::Instance;
use crate::world::orewyn::plugin::types as t;

/// Runs the job, when the call of this copy is one: its result is a raised event, and
/// nothing else comes out.
pub(super) fn run_if_asked(
    inst: &mut dyn Instance,
    ctx: &mut Ctx,
    messages: &[t::Message],
) -> Option<t::TickOutput> {
    let job = messages
        .iter()
        .find(|m| m.from_world == crate::jobs::INPUT_SENDER)?;
    let result = crate::jobs::answer(inst.job(ctx, &job.payload));
    ctx.commands.push(t::Command::Raise(t::RaiseEvent {
        event: crate::jobs::DONE_EVENT.to_string(),
        payload: result,
    }));
    Some(t::TickOutput {
        writes: Vec::new(),
        commands: core::mem::take(&mut ctx.commands),
        decided: Vec::new(),
        verdict: None,
    })
}
