//! Entity tracking for one region: which entities each watcher starts to see,
//! keeps up with, and loses
//! ([ADR-0164](../../../../docs/adr/ADR-0164-spatial-grid-and-tracking.md)).
//!
//! The work is split so that each update is made once: the [`Report`] has one
//! entry for each entity, with the list of watchers. The tracker holds only
//! what watchers were told; the entities stay in the store.
//!
//! Visibility is tested every tick from current positions. One tracker serves one world, so an
//! entity that crosses a region border is seen without a gap
//! ([ADR-0239](../../../../docs/adr/ADR-0239-tracking-in-the-tick.md)). For box, radius and nearest
//! queries each region keeps a [`crate::kernel::grid::SpatialGrid`]; the tracker does not need one.
//!
//! ponytail: the trackers run on the tick thread; run one for each region on the pool, moving
//! the state of each entity between them, when tracking shows up in tick times.

mod input;
mod kind;
mod report;
mod sync;
mod table;
mod update;
mod visibility;

pub use crate::model::{Moved as Movement, pack_degrees};
pub use input::{Flags, Tracked, Watcher};
pub use kind::{EntityKind, KindInfo};
pub use report::{Entry, Report};
pub use update::{Sent, Update};

use std::mem;

use crate::kernel::store::EntityId;
use sync::SyncState;

/// What the tracker keeps for one entity.
#[derive(Debug)]
struct State {
    id: EntityId,
    /// Where this tick's input has it; `None` once it is gone.
    input: Option<usize>,
    sync: SyncState,
    reach: f64,
    /// The watchers of the last tick, in ID order.
    seen: Vec<EntityId>,
    /// The watchers of this tick.
    next: Vec<EntityId>,
    /// Where each of `next` is among the watchers that the tick was given.
    places: Vec<u32>,
}

/// The tracker of one region. Its buffers are reused, so a tick in which
/// nothing new happens allocates nothing.
#[derive(Debug)]
pub struct Tracker {
    percent: u32,
    states: Vec<State>,
    spare: Vec<State>,
    index: visibility::Index,
    report: Report,
}

impl Default for Tracker {
    fn default() -> Self {
        Self::new(100)
    }
}

impl Tracker {
    /// A tracker; `range_percent` is vanilla's
    /// `entity-broadcast-range-percentage`, 100 by default.
    #[must_use]
    pub fn new(range_percent: u32) -> Self {
        Self {
            percent: range_percent,
            states: Vec::new(),
            spare: Vec::new(),
            index: visibility::Index::default(),
            report: Report::default(),
        }
    }

    /// Changes the range, from the next tick.
    pub(crate) fn set_range_percent(&mut self, percent: u32) {
        self.percent = percent;
    }

    /// Runs one tick. `entities` are all entities of the region and
    /// `watchers` all its players, both in rising ID order; an ID that breaks
    /// the order is skipped. An entity that is not given any more is gone. A
    /// watcher that is not given any more is listed as losing what it saw.
    pub fn tick(&mut self, entities: &[Tracked], watchers: &[Watcher]) -> &Report {
        self.tick_where(entities, watchers, |_, _| true)
    }

    /// [`Self::tick`], where a watcher in range sees an entity only if `may` says so.
    pub fn tick_where(
        &mut self,
        entities: &[Tracked],
        watchers: &[Watcher],
        may: impl Fn(&Watcher, &Tracked) -> bool,
    ) -> &Report {
        self.report.clear();
        let widest = self.merge(entities);
        self.look(entities, watchers, widest, may);
        self.collect(entities);
        self.states.retain(|s| s.input.is_some());
        &self.report
    }

    /// Brings the states to this tick's entities. Gone entities stay until the report has them. Returns the widest reach.
    fn merge(&mut self, entities: &[Tracked]) -> f64 {
        mem::swap(&mut self.states, &mut self.spare);
        let mut old = self.spare.drain(..).peekable();
        let mut widest = 0.0_f64;
        let mut last = None;
        for (index, entity) in entities.iter().enumerate() {
            if last.is_some_and(|l| l >= entity.id) {
                continue;
            }
            last = Some(entity.id);
            while let Some(mut gone) = old.next_if(|s| s.id < entity.id) {
                gone.input = None;
                self.states.push(gone);
            }
            let mut state = old.next_if(|s| s.id == entity.id).unwrap_or_else(|| State {
                id: entity.id,
                input: None,
                sync: SyncState::new(entity),
                reach: 0.0,
                seen: Vec::new(),
                next: Vec::new(),
                places: Vec::new(),
            });
            let own = entity.kind.info().map_or(0, |k| k.range);
            // A type with no range is never tracked, passengers or not.
            let chunks = if own == 0 {
                0
            } else {
                own.max(entity.passenger_range)
            };
            state.input = Some(index);
            state.reach = visibility::reach(chunks, self.percent);
            widest = widest.max(state.reach);
            self.states.push(state);
        }
        for mut gone in old {
            gone.input = None;
            self.states.push(gone);
        }
        widest
    }

    /// Adds to each entity the watchers that see it now, in ID order.
    fn look(
        &mut self,
        entities: &[Tracked],
        watchers: &[Watcher],
        widest: f64,
        may: impl Fn(&Watcher, &Tracked) -> bool,
    ) {
        self.index.build(watchers, widest);
        for state in &mut self.states {
            let Some(entity) = state.input.and_then(|i| entities.get(i)) else {
                continue;
            };
            if state.reach <= 0.0 {
                continue;
            }
            for index in self.index.near(entity.position) {
                let Some(watcher) = usize::try_from(index).ok().and_then(|i| watchers.get(i))
                else {
                    continue;
                };
                self.report.examined += 1;
                if entity.id != watcher.id
                    && visibility::sees(watcher, entity.position, state.reach)
                    && may(watcher, entity)
                {
                    state.next.push(watcher.id);
                    state.places.push(index);
                }
            }
        }
    }

    /// Turns the old and new watchers of each entity into the report.
    fn collect(&mut self, entities: &[Tracked]) {
        let report = &mut self.report;
        for state in &mut self.states {
            let appeared = report.push_difference(&state.next, &state.seen);
            let gone = report.push_difference(&state.seen, &state.next);
            let spawn = (!appeared.is_empty()).then_some(state.sync.sent);
            let input = state.input.and_then(|i| entities.get(i));
            let update = input
                .and_then(|e| Some(state.sync.step(e, e.kind.info()?)))
                .filter(|u| !u.is_empty() && !state.next.is_empty());
            mem::swap(&mut state.seen, &mut state.next);
            state.next.clear();
            // Before they are cleared: they are those of the viewers, which `seen` now holds.
            let places = report.push_places(&state.places);
            state.places.clear();
            if appeared.is_empty() && gone.is_empty() && update.is_none() {
                continue;
            }
            let viewers = report.push_all(&state.seen);
            report.entries.push(Entry {
                entity: state.id,
                spawn,
                update,
                appeared,
                viewers,
                places,
                gone,
            });
        }
    }

    /// The watchers that see an entity, in ID order.
    #[must_use]
    pub fn watchers(&self, id: EntityId) -> &[EntityId] {
        let at = self.states.binary_search_by_key(&id, |s| s.id);
        at.ok()
            .and_then(|at| self.states.get(at))
            .map_or(&[], |s| &s.seen)
    }

    /// What watchers were last told about an entity.
    #[must_use]
    pub fn sent(&self, id: EntityId) -> Option<Sent> {
        let at = self.states.binary_search_by_key(&id, |s| s.id).ok()?;
        self.states.get(at).map(|s| s.sync.sent)
    }
}
