//! One batch of events of one type: decide, resolve, apply, react, done.

use std::collections::BTreeMap;

use orewyn_contracts::EventDef;

use super::faults::{closed_cancels, unanswered};
use super::{Chain, Driver, FaultKind};
use crate::kernel::events::names::world_name;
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
                    FaultKind::Unusable => "unusable",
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
                unanswered: unanswered(&decide.faults, i),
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
            let n = super::New {
                event: r.event.into(),
                world: world_name(&r.world),
                body: crate::kernel::events::wire::Body::Custom(r.payload),
                reply: None,
            };
            next.push(self.make(n, None));
        }
        for a in applied {
            let r = a.react(insp, tick);
            let done = r.done(insp, tick);
            let (core, work) = done.into_parts();
            self.driver.done(core, &work);
        }
    }
}
