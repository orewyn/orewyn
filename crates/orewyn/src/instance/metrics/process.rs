//! What the process uses, from the proc file system of Linux. Other systems
//! have no answer here.
//!
//! `ponytail:` Linux only. Upgrade path: `sysinfo`,
//! once an admin on another system asks.

use std::time::Duration;

/// Bytes of physical memory in use.
#[cfg(target_os = "linux")]
pub(super) fn memory() -> Option<usize> {
    let pages = std::fs::read_to_string("/proc/self/statm").ok()?;
    let resident: usize = pages.split_whitespace().nth(1)?.parse().ok()?;
    Some(resident.saturating_mul(rustix::param::page_size()))
}

#[cfg(not(target_os = "linux"))]
pub(super) const fn memory() -> Option<usize> {
    None
}

/// Processor time so far, by the mode of the conventions.
#[cfg(target_os = "linux")]
pub(super) fn cpu_time() -> Vec<(&'static str, Duration)> {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // The second field is the name, in parentheses, which can hold spaces.
    let fields: Vec<&str> = stat
        .rsplit_once(')')
        .map(|(_, rest)| rest.split_whitespace().collect())
        .unwrap_or_default();
    [("user", 11), ("system", 12)]
        .into_iter()
        .filter_map(|(mode, at)| {
            let ticks: u64 = fields.get(at)?.parse().ok()?;
            let each = rustix::param::clock_ticks_per_second();
            Some((mode, Duration::from_millis(ticks * 1000 / each.max(1))))
        })
        .collect()
}

#[cfg(not(target_os = "linux"))]
pub(super) const fn cpu_time() -> Vec<(&'static str, Duration)> {
    Vec::new()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn this_process_uses_memory_and_has_both_kinds_of_time() {
        assert!(super::memory().is_some_and(|bytes| bytes > 1024 * 1024));
        let modes: Vec<&str> = super::cpu_time()
            .into_iter()
            .map(|(mode, _)| mode)
            .collect();
        assert_eq!(modes, ["user", "system"]);
    }
}
