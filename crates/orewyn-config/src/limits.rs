//! The `[plugin-limits]` table.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::settings::{ConfigError, value};

/// The `[plugin-limits]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct LimitsFile {
    /// A call over this logs an overrun.
    pub soft_deadline_ms: u64,
    /// The longest that the tick waits for a call in step.
    pub hard_deadline_ms: u64,
    /// A call over this traps: it guards against a plugin that hangs.
    pub hang_deadline_ms: u64,
    /// Memory for each plugin copy, over all its memories.
    pub memory_mib: u32,
    /// Most memory that the values of `host:cache/shared` of one plugin take; 0 keeps none.
    pub shared_cache_mib: u32,
    /// The most memory that the view which a plugin keeps may alone hold.
    pub view_memory_mib: u32,
    /// The most chunks of view distance that a plugin can give one player, 2 to 32.
    pub view_distance: u32,
    /// A job of `host:jobs` over this is stopped.
    pub job_deadline_ms: u64,
    /// Traps within a minute that pause the plugin.
    pub traps_before_pause: u32,
    /// Renamed to `traps-before-pause`: only refused.
    #[serde(skip_serializing)]
    pub traps_before_disable: Option<crate::config::Gone>,
    /// Gone: only refused, with a message that says why.
    #[serde(skip_serializing)]
    pub max_copies: Option<crate::config::Gone>,
    /// Gone with the message bus: only refused.
    #[serde(skip_serializing)]
    pub bus_payload_bytes: Option<crate::config::Gone>,
    /// Gone with the message bus: only refused.
    #[serde(skip_serializing)]
    pub bus_messages_per_tick: Option<crate::config::Gone>,
    /// Most entities that one plugin has, over all worlds, the mobs of its spawn rules
    /// included; 1 to 1000000.
    pub entities: u32,
}

impl Default for LimitsFile {
    fn default() -> Self {
        Self {
            soft_deadline_ms: 5,
            hard_deadline_ms: 20,
            hang_deadline_ms: 10_000,
            memory_mib: 64,
            shared_cache_mib: 256,
            view_memory_mib: 64,
            view_distance: 16,
            job_deadline_ms: 10_000,
            traps_before_pause: 3,
            traps_before_disable: None,
            max_copies: None,
            bus_payload_bytes: None,
            bus_messages_per_tick: None,
            entities: 1024,
        }
    }
}

/// Time and memory limits for plugin calls, checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginLimits {
    /// A call over this logs an overrun and continues.
    pub soft_deadline: Duration,
    /// The longest that the tick waits for a call in step.
    pub hard_deadline: Duration,
    /// A call over this traps.
    pub hang_deadline: Duration,
    /// Memory for each plugin and each job, in MiB.
    pub memory_mib: u32,
    /// Most memory of the shared cache of each plugin, in MiB.
    pub shared_cache_mib: u32,
    /// The most memory of a kept view, in MiB.
    pub view_memory_mib: u32,
    /// The most view distance that a plugin can give a player.
    pub view_distance: u32,
    /// A job over this is stopped.
    pub job_deadline: Duration,
    /// Traps within a minute that pause the plugin.
    pub traps_before_pause: u32,
    /// Most entities of one plugin.
    pub entities: u32,
}

impl PluginLimits {
    /// These limits with what a plugin asks for, where that is more. A limit is
    /// never lowered, and the soft deadline stays.
    #[must_use]
    pub fn raised(mut self, hard_deadline_ms: Option<u64>, memory_mib: Option<u32>) -> Self {
        if let Some(ms) = hard_deadline_ms {
            self.hard_deadline = self.hard_deadline.max(Duration::from_millis(ms));
            self.hang_deadline = self.hang_deadline.max(self.hard_deadline);
        }
        if let Some(mib) = memory_mib {
            self.memory_mib = self.memory_mib.max(mib);
        }
        self
    }
}

/// Above any number that a tick can run, and it bounds what one plugin makes the instance
/// hold.
const MAX_ENTITIES: u32 = 1_000_000;

/// Half a tick at 20 TPS: the hard deadline stays under it.
const HALF_TICK_MS: u64 = 25;

/// A job holds one of the job threads, so it does not run for longer than a minute.
const MAX_JOB_DEADLINE_MS: u64 = 60_000;

/// A handler that runs longer holds its plugin, and a stop of the instance, for too long.
const MAX_HANG_DEADLINE_MS: u64 = 60_000;

/// Checks what bounds the shares of one plugin.
fn shares(f: &LimitsFile) -> Result<(), ConfigError> {
    if f.shared_cache_mib > 4096 {
        return Err(value("plugin-limits.shared-cache-mib", "must be 0 to 4096"));
    }
    if f.view_memory_mib == 0 || f.view_memory_mib > 4096 {
        return Err(value("plugin-limits.view-memory-mib", "must be 1 to 4096"));
    }
    if !(2..=32).contains(&f.view_distance) {
        return Err(value("plugin-limits.view-distance", "must be 2 to 32"));
    }
    Ok(())
}

pub(crate) fn limits(f: &LimitsFile) -> Result<PluginLimits, ConfigError> {
    if f.hard_deadline_ms >= HALF_TICK_MS || f.hard_deadline_ms == 0 {
        return Err(value(
            "plugin-limits.hard-deadline-ms",
            "must be at least 1 and under 25 (half a tick)",
        ));
    }
    if f.soft_deadline_ms == 0 || f.soft_deadline_ms >= f.hard_deadline_ms {
        return Err(value(
            "plugin-limits.soft-deadline-ms",
            "must be at least 1 and less than the hard deadline",
        ));
    }
    if f.hang_deadline_ms < f.hard_deadline_ms || f.hang_deadline_ms > MAX_HANG_DEADLINE_MS {
        return Err(value(
            "plugin-limits.hang-deadline-ms",
            "must be at least the hard deadline and at most 60000",
        ));
    }
    if f.memory_mib == 0 || f.memory_mib > 4096 {
        return Err(value("plugin-limits.memory-mib", "must be 1 to 4096"));
    }
    shares(f)?;
    if f.job_deadline_ms == 0 || f.job_deadline_ms > MAX_JOB_DEADLINE_MS {
        return Err(value("plugin-limits.job-deadline-ms", "must be 1 to 60000"));
    }
    if f.traps_before_disable.is_some() {
        return Err(value(
            "plugin-limits.traps-before-disable",
            "is now `traps-before-pause`: a plugin is paused, not turned off",
        ));
    }
    if f.traps_before_pause == 0 {
        return Err(value(
            "plugin-limits.traps-before-pause",
            "must be at least 1",
        ));
    }
    if f.entities == 0 || f.entities > MAX_ENTITIES {
        return Err(value("plugin-limits.entities", "must be 1 to 1000000"));
    }
    for (key, set) in [
        ("plugin-limits.max-copies", &f.max_copies),
        ("plugin-limits.bus-payload-bytes", &f.bus_payload_bytes),
        (
            "plugin-limits.bus-messages-per-tick",
            &f.bus_messages_per_tick,
        ),
    ] {
        if set.is_some() {
            return Err(value(key, crate::config::plugins::RUNS_ONCE));
        }
    }
    Ok(PluginLimits {
        soft_deadline: Duration::from_millis(f.soft_deadline_ms),
        hard_deadline: Duration::from_millis(f.hard_deadline_ms),
        hang_deadline: Duration::from_millis(f.hang_deadline_ms),
        memory_mib: f.memory_mib,
        shared_cache_mib: f.shared_cache_mib,
        view_memory_mib: f.view_memory_mib,
        view_distance: f.view_distance,
        job_deadline: Duration::from_millis(f.job_deadline_ms),
        traps_before_pause: f.traps_before_pause,
        entities: f.entities,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests fail loudly")]
mod tests {
    use super::*;

    #[test]
    fn a_request_raises_a_limit_and_never_lowers_one() {
        let base = limits(&LimitsFile::default()).unwrap();
        let more = base.raised(Some(200), Some(256));
        assert_eq!(more.hard_deadline, Duration::from_millis(200));
        assert_eq!(more.memory_mib, 256);
        assert_eq!(base.raised(Some(1), Some(1)), base);
        assert_eq!(base.raised(None, None), base);
    }
}
