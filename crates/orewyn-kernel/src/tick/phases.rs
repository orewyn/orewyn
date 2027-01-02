//! The steps before the pipeline runs: Prepare, on the tick thread.
//!
//! 1. Drain the edge queues: joins and leaves, then client actions.
//! 2. Bring the active sections of each world up to date.
//!
//! Which sections are active does not change inside a tick.

use crate::kernel::slot::port::PluginCall;
use std::collections::BTreeSet;

use crate::kernel::events::chain::New;
use crate::kernel::events::wire::Body;
use crate::kernel::pipeline::jobs::Job;

use orewyn_contracts::contracts::Handle;

use crate::kernel::players::POSITION;
use crate::kernel::plugin_input::HostMessage;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tick::intake::Step;

/// The sender of the message of a due timer.
const TIMERS: &str = "host:schedule/timers";

impl State {
    /// Prepare: presence, movements, then the active sections.
    pub(crate) fn prepare(&mut self) {
        self.settle_presence();
        // Player events that no action came before, then the rest in their order.
        let mut steps = self.tick_steps();
        let first = steps.iter().position(|s| matches!(s, Step::Acts(_)));
        let rest = steps.split_off(first.unwrap_or(steps.len()));
        for step in steps {
            self.apply_step(step);
        }
        self.recheck_access();
        self.moves.new_tick();
        self.tick_melee();
        self.sync_attributes();
        for step in rest {
            self.apply_step(step);
        }
        self.publish_stances();
        self.publish_inventories();
        self.update_active();
    }

    /// Sets where a player is, in the kernel and in the component.
    pub(crate) fn set_position(&mut self, entity: EntityId, position: Position) {
        let name = self.members.get(&entity).map_or("", String::as_str);
        let world = self.members.get(&entity).map_or(
            Handle {
                slot: u32::MAX,
                generation: 0,
            },
            |w| self.handles.ensure_world(w),
        );
        let row = position.row(world);
        let _ = self
            .staged
            .set(&mut self.store, name, (entity, POSITION), &row);
        self.activity.place(entity, position);
    }

    /// Brings the active sections of each world up to date.
    fn update_active(&mut self) {
        for (world, chunks) in &mut self.chunks {
            if let Some(sections) = chunks.changed_circuit_sections() {
                self.activity.set_circuits(world, sections);
            }
        }
        self.activity.update(&self.members);
    }

    /// Puts a message in the inbox of each plugin that a due timer is for. A one-shot of
    /// a plugin that is not loaded waits for it.
    fn deliver_timers(&mut self) {
        for (seq, (plugin, name, last)) in (0..).zip(self.worlds.fire_timers()) {
            if self.plugin_runs(&plugin) {
                self.inboxes.entry(plugin).or_default().push(HostMessage {
                    from: TIMERS.to_owned(),
                    seq,
                    payload: name.into_bytes(),
                });
            } else if last {
                self.worlds.retry_timer(plugin, name);
            }
        }
    }

    /// Events raised outside the chain run in the next tick.
    pub(crate) fn defer_raised(&mut self, raised: Vec<crate::kernel::events::chain::Raise>) {
        self.deferred.extend(raised.into_iter().map(|r| New {
            event: r.event.into(),
            world: crate::kernel::events::world_name(&r.world),
            body: Body::Custom(r.payload),
            reply: None,
        }));
    }

    /// Calls each plugin that hears the tick, has a message or has a due timer, once.
    pub(crate) fn run_systems(&mut self) {
        self.deliver_timers();
        let (tick, online) = (self.tick, !self.players.is_empty());
        let mut hearing = BTreeSet::new();
        for &i in self.routes.tick_listeners() {
            let Some(slot) = self.slots.get_mut(i) else {
                continue;
            };
            // A message, such as a due timer, calls it anyway.
            slot.called |= self.inboxes.contains_key(slot.manifest.id.as_str());
            if slot.wakes(tick, online) {
                hearing.insert(i);
            }
        }
        let mut due = hearing.clone();
        due.extend(self.inboxes.keys().filter_map(|id| self.routes.slot(id)));
        let jobs = due
            .into_iter()
            .filter_map(|i| self.system_job(i, hearing.contains(&i)))
            .collect();
        for (i, result) in self.run_jobs(jobs) {
            let raised = self.accept(i, result.unwrap_or_default());
            self.defer_raised(raised);
        }
        self.slots.iter_mut().for_each(|slot| slot.called = false);
        // Only now has every plugin had the tick in which it reads what it fetched.
        self.worlds.drop_fetched();
    }

    /// The call of the plugin in `slot` at the end of the tick, with the tick event when it
    /// `hears` it. A paused plugin gets none, and neither does one whose late handler still
    /// runs and has no message: its ticks add up in the next event.
    fn system_job(&mut self, slot: usize, hears: bool) -> Option<Job> {
        let plugin = self.slots.get_mut(slot)?;
        let id = plugin.manifest.id.as_str();
        let behind =
            plugin.pause.is_paused() || (plugin.lane.stalled() && !self.inboxes.contains_key(id));
        let ticked = hears
            .then(|| plugin.take_tick(self.tick, !behind))
            .flatten();
        if behind {
            return None;
        }
        let messages = self
            .inboxes
            .remove(plugin.manifest.id.as_str())
            .unwrap_or_default();
        Some(Job {
            slot,
            kind: PluginCall::Tick,
            fill: Box::new(move |input| {
                input.messages = messages;
                input.ticked = ticked;
            }),
        })
    }
}
