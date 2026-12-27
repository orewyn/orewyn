//! The pause of a plugin that keeps trapping: when it starts, how long it lasts and what
//! waits for its end
//! ([ADR-0663](../../../../docs/adr/ADR-0663-a-plugin-that-keeps-trapping-is-paused.md)).

use std::collections::{BTreeMap, VecDeque};
use std::sync::PoisonError;

use crate::kernel::events::wire::Reaction;
use crate::kernel::plugin::WorldEvent;
use crate::kernel::stats::KernelStats;

/// The time in which `traps-before-pause` traps start a pause: 1 minute of ticks.
const BURST: u64 = 60 * 20;
/// Without a trap for this long, the count starts again: 10 minutes of ticks.
const CALM: u64 = 10 * 60 * 20;
/// The first pause and the longest, in ticks: 1 and 30 seconds.
const FIRST: u64 = 20;
const LONGEST: u64 = 30 * 20;
/// The most events, and the most messages, that wait for a paused plugin.
///
/// `ponytail:` one size for every plugin; the inbox limit of the config replaces it (#1992).
pub(crate) const QUEUE: usize = 1024;
/// The most held events that one tick gives back, so that the call keeps its deadline.
const BATCH: usize = 64;

/// What one plugin's traps have led to, and what waits for it.
#[derive(Default)]
pub(crate) struct Pause {
    /// The ticks of the traps of the last minute, before the first pause.
    recent: VecDeque<u64>,
    /// The pauses in a row.
    strikes: u32,
    /// The tick of the last trap.
    last: u64,
    /// The tick that ends the pause; `None` while the plugin runs.
    until: Option<u64>,
    reactions: VecDeque<Reaction>,
    events: VecDeque<WorldEvent>,
}

impl Pause {
    /// Counts `n` traps of this tick. Returns whether they paused the plugin: the
    /// `limit`th trap within a minute does, and each one after it doubles the pause.
    pub(crate) fn trapped(&mut self, tick: u64, n: u32, limit: u32) -> bool {
        if self.last + CALM <= tick {
            (self.strikes, self.recent) = (0, VecDeque::new());
        }
        self.last = tick;
        let before = self.strikes;
        for _ in 0..n {
            if self.strikes > 0 {
                self.strikes = self.strikes.saturating_add(1);
                continue;
            }
            self.recent.retain(|at| at + BURST > tick);
            self.recent.push_back(tick);
            if self.recent.len() >= limit as usize {
                self.strikes = 1;
            }
        }
        if self.strikes == before {
            return false;
        }
        let doubled = 1_u64.checked_shl(self.strikes - 1).unwrap_or(u64::MAX);
        self.until = Some(tick + FIRST.saturating_mul(doubled).min(LONGEST));
        true
    }

    /// Whether no call goes to the plugin now.
    pub(crate) const fn is_paused(&self) -> bool {
        self.until.is_some()
    }

    /// The ticks that the pause still lasts.
    pub(crate) fn left(&self, tick: u64) -> u64 {
        self.until.map_or(0, |until| until.saturating_sub(tick))
    }

    /// Ends a pause whose time is over. Returns whether it ended one.
    pub(crate) fn end_when_due(&mut self, tick: u64) -> bool {
        let due = self.until.is_some_and(|until| until <= tick);
        if due {
            self.until = None;
        }
        due
    }

    /// Ends the pause and forgets the traps, for new code or a plugin that became critical.
    /// What waits stays.
    pub(crate) fn forgive(&mut self) {
        (self.strikes, self.until) = (0, None);
        self.recent.clear();
    }

    /// Whether new events wait: during a pause, and until those of it are given.
    pub(crate) fn holds(&self) -> bool {
        self.is_paused() || !self.reactions.is_empty() || !self.events.is_empty()
    }

    /// Keeps the events for the end of the pause. A full queue takes no more.
    pub(crate) fn hold(&mut self, reactions: Vec<Reaction>, events: Vec<WorldEvent>) {
        let room = QUEUE.saturating_sub(self.reactions.len() + self.events.len());
        let taken = reactions.len().min(room);
        self.reactions.extend(reactions.into_iter().take(taken));
        self.events.extend(events.into_iter().take(room - taken));
    }

    /// The next held events for a plugin that runs again, the oldest first.
    pub(crate) fn release(&mut self) -> Option<(Vec<Reaction>, Vec<WorldEvent>)> {
        if self.is_paused() || !self.holds() {
            return None;
        }
        let taken = self.reactions.len().min(BATCH);
        let reactions = self.reactions.drain(..taken).collect();
        let events = self.events.len().min(BATCH - taken);
        Some((reactions, self.events.drain(..events).collect()))
    }
}

/// What the status says about pauses, and what the test harness asks about traps.
#[derive(Debug, Default)]
pub(crate) struct Pauses {
    now: Vec<(String, String)>,
    /// The first pause of each plugin that had one.
    ever: BTreeMap<String, String>,
    /// The first trap of each plugin that had one.
    trapped: BTreeMap<String, String>,
}

impl KernelStats {
    pub(crate) fn set_paused(&self, now: Vec<(String, String)>) {
        self.paused
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .now = now;
    }

    pub(crate) fn note_pause(&self, plugin: String, why: String) {
        let mut paused = self.paused.lock().unwrap_or_else(PoisonError::into_inner);
        paused.ever.entry(plugin).or_insert(why);
    }

    pub(crate) fn note_trap(&self, plugin: String, why: String) {
        let mut paused = self.paused.lock().unwrap_or_else(PoisonError::into_inner);
        paused.trapped.entry(plugin).or_insert(why);
    }

    /// Every plugin that trapped since the start, with the reason of its first trap.
    #[must_use]
    pub fn traps(&self) -> Vec<(String, String)> {
        let paused = self.paused.lock().unwrap_or_else(PoisonError::into_inner);
        paused.trapped.clone().into_iter().collect()
    }

    /// The plugins that are paused now, with the reason and how long the pause lasts.
    #[must_use]
    pub fn paused_plugins(&self) -> Vec<(String, String)> {
        self.paused
            .try_lock()
            .map(|p| p.now.clone())
            .unwrap_or_default()
    }

    /// Every plugin that was paused since the start, with the reason of its first pause.
    #[must_use]
    pub fn pauses(&self) -> Vec<(String, String)> {
        self.paused
            .try_lock()
            .map(|p| p.ever.clone().into_iter().collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pause(p: &mut Pause, tick: u64) -> u64 {
        assert!(p.trapped(tick, 1, 3));
        p.left(tick)
    }

    #[test]
    fn the_third_trap_in_a_minute_pauses_and_each_further_one_doubles_the_pause() {
        let mut p = Pause::default();
        assert!(!p.trapped(20_000, 1, 3));
        assert!(!p.trapped(20_001, 1, 3));
        let lengths: Vec<u64> = (0..7).map(|k| pause(&mut p, 20_002 + k)).collect();
        assert_eq!(lengths, [20, 40, 80, 160, 320, 600, 600]);
    }

    #[test]
    fn traps_far_apart_never_pause_and_ten_calm_minutes_start_the_count_again() {
        let mut p = Pause::default();
        for k in 1..20 {
            assert!(!p.trapped(k * BURST, 1, 3));
        }
        assert!(p.trapped(30_000, 3, 3));
        assert!(p.end_when_due(30_020) && !p.is_paused());
        assert!(!p.trapped(30_000 + CALM, 1, 3));
    }
}
