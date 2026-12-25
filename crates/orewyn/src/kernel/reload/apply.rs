//! Step 4 and 5 of a reload, on the tick thread, between two ticks.

use std::time::{Duration, Instant};

use crate::plugin::PluginId;

use super::swap::{Parked, Staged};
use super::{Change, ReloadPlan, ReloadRequest};
use crate::kernel::replay::clock;
use crate::kernel::tick::State;

/// Where the time of step 4 went.
pub(super) struct Clock {
    pub(super) started: Instant,
    pub(super) budget: Option<Duration>,
    pub(super) slowest: (Duration, String),
}

impl Clock {
    pub(super) fn step<T>(&mut self, what: String, f: impl FnOnce() -> T) -> T {
        let t = clock::now();
        let out = f();
        let took = t.elapsed();
        if took >= self.slowest.0 {
            self.slowest = (took, what);
        }
        out
    }

    pub(super) fn check(&self) -> Result<(), String> {
        match self.budget {
            Some(b) if self.started.elapsed() > b => Err(format!(
                "the reload took {:?}, over the budget of {b:?}; the slowest step was {} at {:?}",
                self.started.elapsed(),
                self.slowest.1,
                self.slowest.0
            )),
            _ => Ok(()),
        }
    }
}

impl State {
    /// Applies the reload set that waits, if one does. One set for each tick.
    /// Returns whether there was one.
    pub(crate) fn apply_waiting_reload(&mut self) -> bool {
        let Some(request) = self.reload.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return false;
        };
        let ReloadRequest { plan, reply } = request;
        let span = tracing::info_span!(
            parent: None,
            "plugin.reload",
            otel.status_code = tracing::field::Empty,
        );
        let _in = span.enter();
        let outcome = self.apply_reload(plan);
        if let Err(why) = &outcome {
            span.record("otel.status_code", "ERROR");
            tracing::error!(
                target: "orewyn::alert",
                { exception.message = %why },
                "the reload was rolled back and nothing changed"
            );
        }
        self.stats.pace().reloaded(&outcome);
        if outcome.is_ok() {
            self.publish_commands();
        }
        let _ = reply.send(outcome);
        true
    }

    fn apply_reload(&mut self, plan: ReloadPlan) -> Result<(), String> {
        let ReloadPlan {
            graph,
            changes,
            events,
            record,
            commit,
            rollback,
        } = plan;
        let mut clock = Clock {
            started: clock::now(),
            budget: self.cfg.reload_budget,
            slowest: (Duration::ZERO, String::new()),
        };
        let mut staged = Vec::new();
        let mut parked = Vec::new();
        if let Err(why) = self.stage(&changes, &mut staged, &mut parked, &mut clock) {
            drop(staged);
            rollback();
            return Err(why);
        }
        let ids: Vec<String> = changes.iter().map(|c| c.id().to_string()).collect();
        self.swap(changes, staged, parked);
        self.after_swap(graph, events);
        commit();
        self.note_reload(record);
        tracing::info!(
            plugin.ids = %ids.join(", "),
            minecraft.operation.duration = clock.started.elapsed().as_secs_f64(),
            "reload applied between two ticks"
        );
        Ok(())
    }

    /// Step 4: save the old copies and make the new ones, with their state restored.
    // complexity: 28, from before the limit (#1446)
    fn stage(
        &mut self,
        changes: &[Change],
        staged: &mut Vec<Staged>,
        parked: &mut Vec<Parked>,
        clock: &mut Clock,
    ) -> Result<(), String> {
        for change in changes {
            match change {
                Change::Replace { manifest, code, .. } => {
                    let mut first = true;
                    for i in self.copies_of(&manifest.id) {
                        let id = manifest.id.to_string();
                        let (from, label) = self.describe(i);
                        let saved = clock.step(format!("{id}: save"), || {
                            self.slots.get_mut(i).map(|s| s.instance.save_state())
                        });
                        let entries = match saved {
                            Some(Ok(e)) => e,
                            Some(Err(e)) => {
                                return Err(format!("{id}{label}: the save hook failed: {e}"));
                            }
                            None => None,
                        };
                        clock.check()?;
                        let made = clock.step(format!("{id}: restore"), || {
                            self.slots.get_mut(i).map(|s| {
                                s.instance.prepare(code, &from, entries.unwrap_or_default())
                            })
                        });
                        match made {
                            Some(Ok(mut prepared)) => {
                                let (columns, dropped) = if first {
                                    first = false;
                                    self.migrate_columns(i, manifest, &mut prepared, clock)
                                        .map_err(|e| format!("{id}: {e}"))?
                                } else {
                                    (Vec::new(), Vec::new())
                                };
                                staged.push(Staged {
                                    slot: i,
                                    prepared,
                                    columns,
                                    dropped,
                                });
                            }
                            Some(Err(e)) => return Err(format!("{id}{label}: {e}")),
                            None => {}
                        }
                        clock.check()?;
                    }
                }
                Change::Remove(id) => {
                    for i in self.copies_of(id) {
                        let (from, _) = self.describe(i);
                        if let Some(s) = self.slots.get_mut(i)
                            && let Ok(Some(entries)) = s.instance.save_state()
                        {
                            let world = s.world.clone().unwrap_or_default();
                            let region = s.region.map_or(0, |r| r.0);
                            parked.push((id.clone(), world, region, from, entries));
                        }
                    }
                }
                Change::Add { .. } => {}
                Change::Rescope { id, slot, world } => {
                    self.route_state(id, slot.is_some(), world.as_ref(), parked)?;
                }
            }
        }
        Ok(())
    }

    /// The slots of a plugin, copies of every world and region included.
    pub(super) fn copies_of(&self, id: &PluginId) -> Vec<usize> {
        (0..self.slots.len())
            .filter(|i| self.slots.get(*i).is_some_and(|s| s.id() == id))
            .collect()
    }

    /// The version of the plugin in a slot, and a label for messages.
    pub(super) fn describe(&self, i: usize) -> (String, String) {
        self.slots.get(i).map_or_else(Default::default, |s| {
            let label = s.world.as_deref().map_or_else(String::new, |w| {
                s.region
                    .map_or_else(|| format!(" in {w}"), |r| format!(" in {w}, region {r}"))
            });
            (s.manifest.version.to_string(), label)
        })
    }
}

impl State {
    /// Saves every copy that has a save hook, every `save-interval-ticks` ticks.
    pub(crate) fn periodic_saves(&mut self) {
        let every = self.cfg.save_interval;
        if every == 0 || !self.tick.is_multiple_of(every) {
            return;
        }
        for slot in self.slots.iter_mut().filter(|s| s.on) {
            slot.instance.periodic_save();
        }
    }

    /// Records a reload as an input of the tick that follows.
    fn note_reload(&mut self, record: crate::kernel::replay::ReloadRecord) {
        if let Some(t) = &mut self.tap {
            t.reloads.push(record);
        }
    }
}
