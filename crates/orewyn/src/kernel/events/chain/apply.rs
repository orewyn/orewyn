//! Applying one event: re-check against live state, drop what fails, raise
//! children and run them depth-first.

use crate::plugin::EventDef;

use super::{Applied, Chain, Driver, MAX_PAYLOAD, New, Raise};
use crate::kernel::events::resolve::resolve;
use crate::kernel::events::state::{Applying, Event, Raised};
use crate::kernel::events::wire::Body;

impl<D: Driver> Chain<'_, D> {
    /// Applies an event. Returns whether it applied (and so reacts).
    pub(crate) fn apply_one(
        &mut self,
        def: &EventDef,
        e: &mut Event<Applying>,
        next: &mut Vec<Event<Raised>>,
    ) -> bool {
        loop {
            match self.driver.apply(def, &e.core, &e.work.resolution) {
                Applied::Ok(children) => {
                    self.run_children(e, children, next);
                    return true;
                }
                Applied::Refused(why) => {
                    self.insp.note(
                        self.tick,
                        Some(&e.core),
                        &format!("refused at apply: {why}"),
                    );
                    e.core.refused = Some(why);
                    return false;
                }
                Applied::Failed(check) => {
                    if !self.drop_winners(def, e, &check) {
                        let why = format!("check `{check}` failed and no decision is left");
                        self.insp.note(self.tick, Some(&e.core), &why);
                        e.core.refused = Some(why);
                        return false;
                    }
                }
            }
        }
    }

    /// Drops the decisions that won on the fields that name `check`, and
    /// merges again. False if nothing is left to try.
    fn drop_winners(&mut self, def: &EventDef, e: &mut Event<Applying>, check: &str) -> bool {
        let mut any = false;
        let mut left = false;
        for f in def
            .fields
            .iter()
            .filter(|f| f.check.as_deref() == Some(check))
        {
            let winners = e
                .work
                .resolution
                .winners
                .get(&f.name)
                .cloned()
                .unwrap_or_default();
            for i in winners {
                e.work.dropped.insert(i, check.to_owned());
                any = true;
            }
            left |= e
                .work
                .decided
                .iter()
                .enumerate()
                .any(|(i, d)| d.decision.field == f.name && !e.work.dropped.contains_key(&i));
        }
        if !any {
            return false;
        }
        let before = e.work.resolution.records.len();
        let again = resolve(def, &e.work.decided, &e.work.dropped, &e.work.defaults);
        e.work.resolution = again;
        for r in e.work.resolution.records.iter().filter(|r| {
            matches!(
                r.outcome,
                crate::kernel::events::decision::Outcome::Dropped(_)
            )
        }) {
            self.insp.decision(self.tick, &e.core, r);
        }
        let _ = before;
        left
    }

    fn run_children(
        &mut self,
        parent: &Event<Applying>,
        children: Vec<Raise>,
        next: &mut Vec<Event<Raised>>,
    ) {
        for c in children {
            let defined = self.driver.catalog().definer(&c.event).is_some();
            if !defined || c.payload.len() > MAX_PAYLOAD {
                tracing::warn!(
                    plugin.event.parent_id = parent.core.id,
                    plugin.event.id = c.event,
                    "a child event is not defined or is over the payload limit; dropped"
                );
                continue;
            }
            let new = New {
                event: c.event,
                world: if c.world.is_empty() {
                    parent.core.world.clone()
                } else {
                    c.world
                },
                region: c.region.or(parent.core.region),
                body: Body::Custom(c.payload),
                reply: None,
            };
            let child = self.make(new, Some(&parent.core));
            if child.core.depth > self.max_depth {
                let chain: Vec<String> = child
                    .core
                    .chain
                    .iter()
                    .map(|(id, ty)| format!("{id}:{ty}"))
                    .collect();
                let why = format!(
                    "cancelled: depth {} is over `events.max-child-depth` = {}; chain {}",
                    child.core.depth,
                    self.max_depth,
                    chain.join(" > ")
                );
                tracing::warn!(
                    plugin.event.id = child.core.event,
                    exception.message = %why,
                    "a child event was dropped"
                );
                self.insp.note(self.tick, Some(&child.core), &why);
                let _ = child.cut(self.insp, self.tick);
                continue;
            }
            self.run_set(vec![child], next);
        }
    }
}
