//! A step that failed is tried again: at once, then after 1 second, then twice as long each
//! time, up to 1 minute, for as long as something wants the chunk
//! ([ADR-0592](../../../../docs/adr/ADR-0592-a-critical-plugin-is-never-stopped.md)).

use orewyn_contracts::logs::{self, Quote};
use orewyn_shared::world::ChunkPos;

use super::world::WorldChunks;

/// The failures in a row after which a chunk is reported.
const REPORT_AT: u32 = 3;
const SECOND: u64 = 20;
const MINUTE: u64 = 60 * SECOND;

/// The ticks to wait after this many failures in a row.
fn wait(failures: u32) -> u64 {
    match failures {
        0 | 1 => 0,
        n => SECOND.saturating_mul(1 << (n - 2).min(16)).min(MINUTE),
    }
}

impl WorldChunks {
    /// Whether the step of the chunk waits for its next try.
    pub(super) fn waits(&self, pos: ChunkPos) -> bool {
        self.entries
            .get(&pos)
            .is_some_and(|e| e.retry_at > self.tick)
    }

    pub(super) fn step_failed(&mut self, pos: ChunkPos, why: &str) {
        let tick = self.tick;
        let Some(e) = self.entries.get_mut(&pos) else {
            return;
        };
        e.failures = e.failures.saturating_add(1);
        e.retry_at = tick.saturating_add(wait(e.failures));
        let failures = e.failures;
        if failures >= REPORT_AT {
            self.stuck.insert(pos);
        }
        // The error of a generator plugin has the limits of its other errors.
        if let Some(why) = self.quoted(Quote::Fault, why) {
            tracing::warn!(
                minecraft.world.id = %self.ctx.world,
                minecraft.world.chunk.position = ?pos,
                exception.message = %why,
                "a chunk step failed; it is tried again"
            );
        }
        // Limits of its own, so that the lines above cannot use up the alert's.
        if failures == REPORT_AT
            && let Some(why) = self.quoted(Quote::Alert, why)
        {
            tracing::error!(
                target: "orewyn::alert",
                {
                    plugin.id = %self.generator_plugin(),
                    minecraft.world.id = %self.ctx.world,
                    minecraft.world.chunk.position = ?pos,
                    exception.message = %why
                },
                "a chunk keeps failing"
            );
        }
    }

    /// `why` as a line of the instance may hold it; `None` when the line is to be left out.
    fn quoted(&self, kind: Quote, why: &str) -> Option<String> {
        let plugin = self.generator_plugin();
        if plugin.is_empty() {
            Some(why.to_owned())
        } else {
            logs::quote(plugin, kind, why)
        }
    }

    pub(super) fn step_done(&mut self, pos: ChunkPos) {
        if let Some(e) = self.entries.get_mut(&pos) {
            e.failures = 0;
            e.retry_at = 0;
        }
        self.stuck.remove(&pos);
    }

    /// The plugin that generates this world; empty for a built-in generator.
    fn generator_plugin(&self) -> &str {
        let generator = self.providers.generator.as_ref();
        generator.and_then(|g| g.plugin()).unwrap_or_default()
    }

    /// The generator plugin and the chunks in memory that keep failing, if there are any.
    pub(crate) fn failing(&mut self) -> Option<(String, usize)> {
        let entries = &self.entries;
        self.stuck
            .retain(|p| entries.get(p).is_some_and(|e| e.failures >= REPORT_AT));
        let plugin = self.generator_plugin();
        let found = !plugin.is_empty() && !self.stuck.is_empty();
        found.then(|| (plugin.to_owned(), self.stuck.len()))
    }

    /// Whether the chunk cannot be made for now: it, or a chunk that its steps read at a
    /// status that it has not reached, keeps failing.
    pub(super) fn held_up(&self, pos: ChunkPos) -> bool {
        if self.stuck.is_empty() {
            return false;
        }
        let needed = super::plan::required(&self.pipeline, [pos]);
        self.stuck.iter().any(|p| {
            let Some(e) = self.entries.get(p).filter(|e| e.failures >= REPORT_AT) else {
                return false;
            };
            let reached = e.chunk.as_ref().map(|c| c.status);
            needed.get(p).is_some_and(|to| reached < Some(*to))
        })
    }
}
