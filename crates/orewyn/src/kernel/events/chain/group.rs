//! One batch of events of one type: decide, resolve, apply, react, done.

use std::collections::BTreeMap;

use crate::plugin::EventDef;

use super::{Chain, Driver, FaultKind, closed_cancels};
use crate::kernel::events::decision::Outcome;
use crate::kernel::events::resolve::{Decided, resolve};
use crate::kernel::events::state::{Applying, Event, Raised, Resolved, Work};

impl<D: Driver> Chain<'_, D> {
    pub(crate) fn run_group(
        &mut self,
        (number, def): (usize, &EventDef),
        events: Vec<Event<Raised>>,
        next: &mut Vec<Event<Raised>>,
    ) {
        let (tick, insp) = (self.tick, self.insp);
        let deciding: Vec<_> = events.into_iter().map(|e| e.decide(insp, tick)).collect();
        let mut decide = if def.fields.is_empty() {
            super::Decide::default()
        } else {
            let cores: Vec<_> = deciding.iter().map(|e| &e.core).collect();
            self.driver.decide(number, def, &cores)
        };
        for f in &decide.faults {
            for field in &f.fields {
                let what = match f.kind {
                    FaultKind::TimedOut => "timed-out",
                    FaultKind::Overran => "overran",
                };
                insp.fault(tick, &def.id, f.origin.plugin.as_str(), field, what);
            }
        }
        let mut resolved: Vec<Event<Resolved>> = Vec::new();
        for (i, e) in deciding.into_iter().enumerate() {
            let mut decided: Vec<Decided> = decide
                .per_item
                .get_mut(i)
                .map(std::mem::take)
                .unwrap_or_default();
            let (closed, by) = closed_cancels(def, &decide.faults, i);
            decided.extend(closed);
            let defaults = self.driver.defaults(&e.core);
            let resolution = resolve(def, &decided, &BTreeMap::new(), &defaults);
            for r in &resolution.records {
                insp.decision(tick, &e.core, r);
            }
            for n in &resolution.notes {
                insp.note(tick, Some(&e.core), n);
            }
            let work = Work {
                decided,
                defaults,
                dropped: BTreeMap::new(),
                resolution,
                closed_by: by.into_iter().collect(),
            };
            resolved.push(e.resolve(work, insp, tick));
        }
        self.apply_group((number, def), resolved, next);
    }

    fn apply_group(
        &mut self,
        (number, def): (usize, &EventDef),
        resolved: Vec<Event<Resolved>>,
        next: &mut Vec<Event<Raised>>,
    ) {
        let (tick, insp) = (self.tick, self.insp);
        let mut applied: Vec<Event<Applying>> = Vec::new();
        for e in resolved {
            if e.cancelled() && !e.core.body.happened() {
                let done = e.cancel(insp, tick);
                let (core, work) = done.into_parts();
                self.driver.done(core, &work);
            } else {
                let mut a = e.apply(insp, tick);
                if self.apply_one(def, &mut a, next) {
                    applied.push(a);
                } else {
                    let done = a.refuse(insp, tick);
                    let (core, work) = done.into_parts();
                    self.driver.done(core, &work);
                }
            }
        }
        if applied.is_empty() {
            return;
        }
        let items: Vec<_> = applied
            .iter()
            .map(|e| (&e.core, &e.work.resolution))
            .collect();
        let raised = self.driver.react(number, def, &items);
        for r in raised {
            if r.payload.len() > super::MAX_PAYLOAD {
                tracing::warn!(
                    plugin.event.id = r.event,
                    "an event raised in react is over the payload limit; dropped"
                );
                continue;
            }
            let Some(def) = self.driver.catalog().get(&r.event) else {
                tracing::warn!(
                    plugin.event.id = r.event,
                    "react raised an event that nobody defines; dropped"
                );
                continue;
            };
            if self.driver.catalog().definer(&def.id).is_none() {
                tracing::warn!(
                    plugin.event.id = r.event,
                    "react raised an event of the host; dropped"
                );
                continue;
            }
            let n = super::New {
                event: r.event,
                world: r.world,
                body: crate::kernel::events::wire::Body::Custom(r.payload),
                reply: None,
            };
            let e = self.make(n, None);
            next.push(e);
        }
        for a in applied {
            let r = a.react(insp, tick);
            let done = r.done(insp, tick);
            let (core, work) = done.into_parts();
            self.driver.done(core, &work);
        }
    }
}

/// Whether an outcome counts as a decision that decided something.
#[allow(dead_code, reason = "used by the inspector tests")]
pub(crate) const fn decided(o: &Outcome) -> bool {
    matches!(o, Outcome::Won | Outcome::Agreed | Outcome::Combined)
}
