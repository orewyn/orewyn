//! The one call of a job copy ([`crate::jobs`]).

use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::rt::Instance;
use crate::world::orewyn::plugin::send;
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
        .find(|m| m.sender == crate::jobs::INPUT_SENDER)?;
    let result = crate::jobs::encoded(inst.job(ctx, &job.payload));
    // A job copy has no other way out, so the host never refuses this.
    let _ = send::raise(crate::jobs::DONE_EVENT, &result);
    Some(t::TickOutput {
        decided: Vec::new(),
        verdict: None,
    })
}
