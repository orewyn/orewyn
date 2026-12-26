//! The steps before the pipeline runs: Prepare, on the tick thread.
//!
//! 1. Drain the edge queues: joins and leaves, then client actions.
//! 2. Bring the active sections of each world up to date.
//!
//! Which sections are active does not change inside a tick.

use crate::kernel::events::chain::New;
use crate::kernel::events::wire::Body;
use crate::kernel::pipeline::jobs::Job;

use crate::plugin::contracts::Handle;

use crate::kernel::players::POSITION;
use crate::kernel::plugin_input::HostMessage;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The sender of the message of a due timer.
const TIMERS: &str = "host:schedule/timers";

impl State {
    /// Prepare: presence, movements, then the active sections.
    pub(crate) fn prepare(&mut self) {
        self.apply_presence();
        self.recheck_access();
        self.moves.clear();
        self.tick_melee();
        self.sync_attributes();
        self.apply_actions();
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
    /// a plugin that is off waits for it.
    ///
    /// `ponytail:` a scan of the plugins for each due timer; upgrade path: index them by ID.
    fn deliver_timers(&mut self) {
        for (seq, (plugin, name, last)) in (0..).zip(self.worlds.fire_timers()) {
            let runs = self.slots.iter().any(|s| s.on && s.id().as_str() == plugin);
            if runs {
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

    /// Events that a system call raised run in the next tick.
    pub(crate) fn defer_raised(&mut self, raised: Vec<crate::kernel::events::chain::Raise>) {
        for r in raised {
            if self.catalog.definer(&r.event).is_some() {
                self.deferred.push(New {
                    event: r.event,
                    world: String::new(),
                    body: Body::Custom(r.payload),
                    reply: None,
                });
            }
        }
    }

    /// Calls each plugin that has queries, a message or a due timer, once.
    pub(crate) fn run_systems(&mut self) {
        self.deliver_timers();
        let mut jobs = Vec::new();
        for i in 0..self.slots.len() {
            let Some(slot) = self.slots.get(i) else {
                continue;
            };
            if !slot.on {
                continue;
            }
            let has_queries = !slot.manifest.queries.is_empty();
            let messages = if self.inboxes.is_empty() {
                Vec::new()
            } else {
                self.inboxes
                    .remove(slot.manifest.id.as_str())
                    .unwrap_or_default()
            };
            if !has_queries && messages.is_empty() {
                continue;
            }
            jobs.push(Job {
                slot: i,
                fill: Box::new(move |input| input.messages = messages),
            });
        }
        for (i, result) in self.run_jobs(jobs) {
            if let Ok(out) = result {
                let raised = self.accept(i, out);
                if !raised.is_empty() {
                    self.defer_raised(raised);
                }
            }
        }
    }
}
