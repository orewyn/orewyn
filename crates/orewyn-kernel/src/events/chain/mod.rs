//! The chain: runs events through the states, children depth-first and
//! events raised in React generation by generation
//! ([ADR-0040](../../../../../docs/adr/ADR-0040-react-generations.md)).

mod apply;
mod group;

use std::collections::{BTreeMap, BTreeSet};

use orewyn_contracts::EventDef;

use super::catalog::Catalog;
use super::decision::Origin;
use super::inspector::Inspector;
use super::resolve::{Decided, Defaults, Resolution};
use super::state::{Core, Event, Raised, Reply};
use super::wire::Body;

/// The most bytes in the payload of a raised event.
pub const MAX_PAYLOAD: usize = 64 * 1024;

/// A plugin call that did not give its decisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FaultKind {
    /// A trap or a hard deadline.
    TimedOut,
    /// The soft deadline passed; the decisions still count.
    Overran,
}

/// What a plugin's failed or slow call affects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// The plugin and its band.
    pub origin: Origin,
    /// What happened.
    pub kind: FaultKind,
    /// The fields the plugin declared for the event.
    pub fields: Vec<String>,
    /// The items that were in the plugin's batch, by index.
    pub items: Vec<usize>,
}

/// What the plugins decided for a batch.
#[derive(Debug, Default)]
pub struct Decide {
    /// The decisions for each item, in the order of the batch.
    pub per_item: Vec<Vec<Decided>>,
    /// Calls that timed out, trapped or overran.
    pub faults: Vec<Fault>,
}

/// An event that a plugin or an apply raised. The [`Driver`] gives the chain only
/// events that the raiser may raise: the chain does not check them again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raise {
    /// The event type.
    pub event: String,
    /// The world, or empty.
    pub world: String,
    /// The payload.
    pub payload: Vec<u8>,
}

/// What applying an event gave.
#[derive(Debug)]
pub enum Applied {
    /// The result stands. These events were raised.
    Ok(Vec<Raise>),
    /// A check failed against live state.
    Failed(String),
    /// The event cannot be applied, for a reason that is not a decision.
    Refused(String),
}

/// What the chain needs from the kernel: the calls into plugins and the
/// effects on live state.
pub trait Driver {
    /// The events that this instance knows.
    fn catalog(&self) -> &Catalog;
    /// What each field is before any decision.
    fn defaults(&mut self, core: &Core) -> Defaults;
    /// Calls the subscribed handlers. Read-only.
    fn decide(&mut self, number: usize, def: &EventDef, items: &[&Core]) -> Decide;
    /// Re-checks and applies the result of one event against live state.
    fn apply(&mut self, def: &EventDef, core: &Core, res: &Resolution) -> Applied;
    /// Lets handlers react to the events that were applied. Returns what they raised.
    fn react(
        &mut self,
        number: usize,
        def: &EventDef,
        items: &[(&Core, &Resolution)],
    ) -> Vec<Raise>;
    /// The event is done: answer the edge and clean up.
    fn done(&mut self, core: Core, work: &super::state::Work);
}

/// Runs events for one tick.
pub struct Chain<'a, D: Driver> {
    /// The kernel.
    pub driver: &'a mut D,
    /// The inspector.
    pub insp: &'a Inspector,
    /// The next event ID.
    pub next_id: &'a mut u64,
    /// The tick number.
    pub tick: u64,
    /// `events.max-child-depth`.
    pub max_depth: u32,
}

/// An event to raise, before it has an ID.
#[derive(Debug)]
pub struct New {
    /// The event type.
    pub event: String,
    /// The world, or empty.
    pub world: String,
    /// The input.
    pub body: Body,
    /// Where the edge waits for the answer.
    pub reply: Option<Reply>,
}

impl<D: Driver> Chain<'_, D> {
    pub(crate) fn make(&mut self, n: New, parent: Option<&Core>) -> Event<Raised> {
        *self.next_id += 1;
        let mut chain = parent.map(|p| p.chain.clone()).unwrap_or_default();
        if let Some(p) = parent {
            chain.push((p.id, p.event.clone()));
        }
        let core = Core {
            id: *self.next_id,
            event: n.event,
            world: n.world,
            parent: parent.map(|p| p.id),
            depth: parent.map_or(1, |p| p.depth + 1),
            chain,
            body: n.body,
            reply: n.reply,
            refused: None,
        };
        Event::raise(core, self.insp, self.tick)
    }

    /// Runs the events and everything they raise. Events raised in React
    /// run in generations after the chain; after `max_depth` generations the
    /// rest are returned, to run in the next tick.
    pub fn run(&mut self, first: Vec<New>) -> Vec<Event<Raised>> {
        let mut batch: Vec<Event<Raised>> = first.into_iter().map(|n| self.make(n, None)).collect();
        let mut generation = 0;
        while !batch.is_empty() {
            if generation >= self.max_depth {
                let left = batch.len();
                tracing::warn!(
                    minecraft.operation.dropped = left,
                    "events raised in react passed {} generations; the rest wait for the next tick",
                    self.max_depth
                );
                self.insp.note(
                    self.tick,
                    None,
                    &format!(
                        "{left} events deferred to the next tick after {generation} generations"
                    ),
                );
                return batch;
            }
            let mut next = Vec::new();
            self.run_set(batch, &mut next);
            batch = next;
            generation += 1;
        }
        Vec::new()
    }

    /// Runs a set of raised events, one batch for each event type in order
    /// of first appearance.
    pub(crate) fn run_set(&mut self, set: Vec<Event<Raised>>, next: &mut Vec<Event<Raised>>) {
        let mut groups: Vec<(String, Vec<Event<Raised>>)> = Vec::new();
        for e in set {
            match groups.iter_mut().find(|(t, _)| *t == e.core.event) {
                Some((_, v)) => v.push(e),
                None => groups.push((e.core.event.clone(), vec![e])),
            }
        }
        for (ty, events) in groups {
            let catalog = self.driver.catalog();
            let found = catalog.number(&ty).zip(catalog.get(&ty).cloned());
            let Some((number, def)) = found else {
                tracing::warn!(
                    plugin.event.id = ty,
                    "an event that nobody defines was dropped"
                );
                continue;
            };
            self.run_group((number, &def), events, next);
        }
    }
}

/// The plugins that gave no decisions for `item`, with their fields.
pub(crate) fn unanswered(faults: &[Fault], item: usize) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for f in faults
        .iter()
        .filter(|f| f.kind == FaultKind::TimedOut && f.items.contains(&item))
    {
        let plugin = f.origin.plugin.to_string();
        out.extend(f.fields.iter().map(|field| (plugin.clone(), field.clone())));
    }
    out
}

/// Fail-closed fields of a plugin that timed out, as Cancels in its band.
pub(crate) fn closed_cancels(
    def: &EventDef,
    faults: &[Fault],
    item: usize,
) -> (Vec<Decided>, Vec<(String, String)>) {
    let mut out = Vec::new();
    let mut by = BTreeMap::new();
    for f in faults
        .iter()
        .filter(|f| f.kind == FaultKind::TimedOut && f.items.contains(&item))
    {
        for name in &f.fields {
            let closed = def.field(name).is_some_and(|fd| {
                fd.timeout == orewyn_contracts::Timeout::Closed
                    && fd.rule == orewyn_contracts::MergeRule::Veto
            });
            if closed {
                out.push(Decided {
                    origin: f.origin.clone(),
                    decision: super::wire::Decision {
                        field: name.clone(),
                        op: super::wire::Op::Cancel,
                    },
                });
                by.insert(f.origin.plugin.to_string(), name.clone());
            }
        }
    }
    (out, by.into_iter().collect())
}
