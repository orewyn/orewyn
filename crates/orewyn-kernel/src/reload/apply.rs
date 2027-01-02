//! Step 4 and 5 of a reload, on the tick thread, between two ticks.

use crate::kernel::slot::PluginSlot;
use orewyn_contracts::logs;
use orewyn_model::clock::SharedClock;
use std::time::{Duration, Instant};

use orewyn_contracts::{Manifest, PluginId};

use super::swap::{Parked, Staged};
use super::{Change, Code, ReloadPlan, ReloadRequest};
use crate::kernel::tick::State;

/// Where the time of step 4 went.
pub(super) struct Clock {
    pub(super) time: SharedClock,
    pub(super) started: Instant,
    pub(super) budget: Option<Duration>,
    pub(super) slowest: (Duration, String),
}

impl Clock {
    pub(super) fn step<T>(&mut self, what: String, f: impl FnOnce() -> T) -> T {
        let t = self.time.now();
        let out = f();
        let took = self.time.since(t);
        if took >= self.slowest.0 {
            self.slowest = (took, what);
        }
        out
    }

    pub(super) fn check(&self) -> Result<(), String> {
        match self.budget {
            Some(b) if self.time.since(self.started) > b => Err(format!(
                "the reload took {:?}, over the budget of {b:?}; the slowest step was {} at {:?}",
                self.time.since(self.started),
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
                { exception.message = %logs::cut(why) },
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
            started: self.events.clock().now(),
            time: self.events.clock(),
            budget: self.cfg.reload_budget,
            slowest: (Duration::ZERO, String::new()),
        };
        let mut staged = Vec::new();
        let mut parked = Vec::new();
        if let Err(why) = self
            .still_unused(&changes)
            .and_then(|()| self.stage(&changes, &mut staged, &mut parked, &mut clock))
        {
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
            minecraft.operation.duration = clock.time.since(clock.started).as_secs_f64(),
            "reload applied between two ticks"
        );
        Ok(())
    }

    /// Step 4: save the old instances and make the new ones, with their state restored.
    fn stage(
        &mut self,
        changes: &[Change],
        staged: &mut Vec<Staged>,
        parked: &mut Vec<Parked>,
        clock: &mut Clock,
    ) -> Result<(), String> {
        for change in changes {
            match change {
                Change::Replace { manifest, code } => {
                    self.stage_replace(manifest, code, staged, clock)?;
                }
                Change::Remove(id) => {
                    if let Some(i) = self.slot_of(id) {
                        let from = self.version_of(i);
                        if let Some(s) = self.slots.get_mut(i)
                            && let Ok(Some(state)) = s.save_state()
                        {
                            parked.push((id.clone(), from, state));
                        }
                    }
                }
                Change::Restart(new) => {
                    let id = new.id();
                    if let Some(i) = self.slot_of(id) {
                        let from = self.version_of(i);
                        match self.slots.get(i).map(PluginSlot::save_state) {
                            Some(Ok(Some(state))) => parked.push((id.clone(), from, state)),
                            Some(Err(e)) => return Err(format!("{id}: the save hook failed: {e}")),
                            _ => {}
                        }
                    }
                }
                Change::Add(_) => {}
            }
        }
        Ok(())
    }

    /// Saves the old instance of a replaced plugin and restores its state into the new one.
    fn stage_replace(
        &mut self,
        manifest: &Manifest,
        code: &Code,
        staged: &mut Vec<Staged>,
        clock: &mut Clock,
    ) -> Result<(), String> {
        let Some(i) = self.slot_of(&manifest.id) else {
            return Ok(());
        };
        let id = manifest.id.to_string();
        let from = self.version_of(i);
        let saved = clock.step(format!("{id}: save"), || {
            self.slots.get(i).map(PluginSlot::save_state)
        });
        let state = match saved {
            Some(Ok(s)) => s,
            Some(Err(e)) => return Err(format!("{id}: the save hook failed: {e}")),
            None => None,
        };
        clock.check()?;
        let made = clock.step(format!("{id}: restore"), || {
            self.slots
                .get_mut(i)
                .map(|s| s.prepare(code, &from, state.unwrap_or_default()))
        });
        match made {
            Some(Ok(prepared)) => {
                let (prepared, (columns, dropped)) = self
                    .migrate_columns(i, manifest, prepared, clock)
                    .map_err(|e| format!("{id}: {e}"))?;
                staged.push(Staged {
                    slot: i,
                    prepared,
                    columns,
                    dropped,
                });
            }
            Some(Err(e)) => return Err(format!("{id}: {e}")),
            None => {}
        }
        clock.check()?;
        Ok(())
    }

    /// The slot of a plugin.
    fn slot_of(&self, id: &PluginId) -> Option<usize> {
        self.slots.iter().position(|s| s.id() == id)
    }

    /// The version of the plugin in a slot.
    fn version_of(&self, i: usize) -> String {
        self.slots
            .get(i)
            .map_or_else(String::new, |s| s.manifest.version.to_string())
    }
}

impl State {
    /// Saves every plugin that has a save hook, every `save-interval-ticks` ticks. The tick
    /// waits for no save, and the plugins take turns within the interval, so that their
    /// states are not copied all at once. In step with the tick, all save in one tick and it
    /// waits for each, so that every run has the same states.
    pub(crate) fn periodic_saves(&mut self) {
        let every = self.cfg.save_interval;
        if every == 0 {
            return;
        }
        let in_step = self.cfg.call_deadline.is_none();
        let (now, count) = (self.tick % every, self.slots.len() as u64);
        for (at, slot) in (0..).zip(&self.slots) {
            let turn = if in_step { 0 } else { at * every / count };
            if now == turn {
                slot.periodic_save(in_step);
            }
        }
    }

    /// Records a reload as an input of the tick that follows.
    fn note_reload(&mut self, record: crate::kernel::replay::ReloadRecord) {
        if let Some(t) = &mut self.tap {
            t.reloads.push(record);
        }
    }
}
