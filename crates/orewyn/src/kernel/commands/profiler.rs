//! `profiler`.

use crate::model::command::Invocation;

use super::Source;
use crate::kernel::profiler::Profiler;
use crate::kernel::tick::State;

pub(super) fn profiler(st: &mut State, by: &Source, i: &Invocation) {
    if i.syntax == 0 {
        if st.diagnostics.profiler.is_some() {
            return st.reply(by, "The profiler is already running");
        }
        st.diagnostics.profiler = Some(Profiler::new(st.tick));
        return st.success(by, "Started the profiler");
    }
    let Some(run) = st.diagnostics.profiler.take() else {
        return st.reply(by, "The profiler is not running");
    };
    let ticks = run.ticks(st.tick);
    st.success(by, &format!("Stopped the profiler after {ticks} ticks"));
    let report = run.report(&mut st.slots);
    // A player's messages are part of what a replay compares, and timings differ each run.
    if by.player.is_some() {
        for line in &report {
            tracing::info!(target: "orewyn::console", "{line}");
        }
        return st.reply(by, "The report is in the instance log");
    }
    for line in &report {
        st.reply(by, line);
    }
}
