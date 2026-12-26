//! The `[plugin-limits]` table.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::plugins::bad;
use crate::config::settings::ConfigError;

/// The `[plugin-limits]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct LimitsFile {
    /// A call over this logs an overrun.
    pub soft_deadline_ms: u64,
    /// A call over this traps.
    pub hard_deadline_ms: u64,
    /// Memory for each plugin copy.
    pub memory_mib: u32,
    /// A job of `host:jobs` over this is stopped.
    pub job_deadline_ms: u64,
    /// Traps before the plugin is disabled.
    pub traps_before_disable: u32,
    /// Most plugin copies in the instance, over all worlds.
    pub max_copies: u32,
    /// Largest message payload on the message bus, in bytes.
    pub bus_payload_bytes: u32,
    /// Most bus messages that one copy sends in one tick.
    pub bus_messages_per_tick: u32,
    /// Most entities that one plugin has, over all worlds, the mobs of its spawn rules
    /// included; 1 to 1000000.
    pub entities: u32,
}

impl Default for LimitsFile {
    fn default() -> Self {
        Self {
            soft_deadline_ms: 5,
            hard_deadline_ms: 20,
            memory_mib: 64,
            job_deadline_ms: 10_000,
            traps_before_disable: 3,
            max_copies: 256,
            bus_payload_bytes: 64 * 1024,
            bus_messages_per_tick: 1024,
            entities: 1024,
        }
    }
}

/// Time and memory limits for plugin calls, checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginLimits {
    /// A call over this logs an overrun and continues.
    pub soft_deadline: Duration,
    /// A call over this traps.
    pub hard_deadline: Duration,
    /// Memory for each plugin copy and each job, in MiB.
    pub memory_mib: u32,
    /// A job over this is stopped.
    pub job_deadline: Duration,
    /// Traps before the plugin is disabled.
    pub traps_before_disable: u32,
    /// Most plugin copies in the instance.
    pub max_copies: u32,
    /// Largest bus payload, in bytes.
    pub bus_payload_bytes: u32,
    /// Most bus messages that one copy sends in one tick.
    pub bus_messages_per_tick: u32,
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

pub(crate) fn limits(f: &LimitsFile) -> Result<PluginLimits, ConfigError> {
    if f.hard_deadline_ms >= HALF_TICK_MS || f.hard_deadline_ms == 0 {
        return Err(bad(
            "plugin-limits.hard-deadline-ms",
            "must be at least 1 and under 25 (half a tick)",
        ));
    }
    if f.soft_deadline_ms == 0 || f.soft_deadline_ms >= f.hard_deadline_ms {
        return Err(bad(
            "plugin-limits.soft-deadline-ms",
            "must be at least 1 and less than the hard deadline",
        ));
    }
    if f.memory_mib == 0 || f.memory_mib > 4096 {
        return Err(bad("plugin-limits.memory-mib", "must be 1 to 4096"));
    }
    if f.job_deadline_ms == 0 || f.job_deadline_ms > MAX_JOB_DEADLINE_MS {
        return Err(bad("plugin-limits.job-deadline-ms", "must be 1 to 60000"));
    }
    if f.traps_before_disable == 0 {
        return Err(bad(
            "plugin-limits.traps-before-disable",
            "must be at least 1",
        ));
    }
    if f.entities == 0 || f.entities > MAX_ENTITIES {
        return Err(bad("plugin-limits.entities", "must be 1 to 1000000"));
    }
    for (key, n) in [
        ("plugin-limits.max-copies", f.max_copies),
        ("plugin-limits.bus-payload-bytes", f.bus_payload_bytes),
        (
            "plugin-limits.bus-messages-per-tick",
            f.bus_messages_per_tick,
        ),
    ] {
        if n == 0 {
            return Err(bad(key, "must be at least 1"));
        }
    }
    Ok(PluginLimits {
        soft_deadline: Duration::from_millis(f.soft_deadline_ms),
        hard_deadline: Duration::from_millis(f.hard_deadline_ms),
        memory_mib: f.memory_mib,
        job_deadline: Duration::from_millis(f.job_deadline_ms),
        traps_before_disable: f.traps_before_disable,
        max_copies: f.max_copies,
        bus_payload_bytes: f.bus_payload_bytes,
        bus_messages_per_tick: f.bus_messages_per_tick,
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
