//! `profiler`.

use std::time::Duration;

use crate::model::command::Invocation;
use crate::model::operations::Profile;

use super::Source;
use crate::kernel::tick::State;

pub(super) fn profiler(st: &mut State, by: &Source, i: &Invocation) {
    if i.syntax == 0 {
        if !st.start_profiler() {
            return st.reply(by, "The profiler is already running");
        }
        return st.success(by, "Started the profiler");
    }
    let Some(report) = st.stop_profiler() else {
        return st.reply(by, "The profiler is not running");
    };
    let ticks = report.ticks;
    st.success(by, &format!("Stopped the profiler after {ticks} ticks"));
    let report = table(&report);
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

/// A heading and one line for each plugin.
fn table(report: &Profile) -> Vec<String> {
    let width = report.rows.iter().map(|row| row.plugin.len()).max();
    let width = width.unwrap_or(0).max("plugin".len());
    let head = format!(
        "{:width$} {:>10} {:>8} {:>8} {:>7} {:>10} {:>5}",
        "plugin", "time ms", "avg ms", "max ms", "calls", "memory KiB", "traps"
    );
    let ms = |micros: u64| Duration::from_micros(micros).as_secs_f64() * 1000.0;
    let lines = report.rows.iter().map(|row| {
        let calls = u32::try_from(row.calls.max(1)).map_or(f64::MAX, f64::from);
        let average = ms(row.total_micros) / calls;
        format!(
            "{:width$} {:>10.3} {average:>8.3} {:>8.3} {:>7} {:>10} {:>5}",
            row.plugin,
            ms(row.total_micros),
            ms(row.longest_micros),
            row.calls,
            row.memory_bytes / 1024,
            row.traps,
        )
    });
    std::iter::once(head).chain(lines).collect()
}
