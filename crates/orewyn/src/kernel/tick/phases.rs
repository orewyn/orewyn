//! The steps before the pipeline runs: Prepare, on the tick thread.
//!
//! 1. Drain the edge queues: joins and leaves, then client actions.
//! 2. Merge, split and close regions; move entities to their partitions.
//!
//! No region ticks before Prepare is over, so no interaction crosses a
//! region border inside a tick.

use crate::kernel::events::chain::New;
use crate::kernel::events::wire::Body;
use crate::kernel::pipeline::jobs::Job;

use crate::model::RegionKey;
use crate::plugin::contracts::Handle;

use crate::kernel::partition::Position;
use crate::kernel::players::POSITION;
use crate::kernel::plugin_input::BusMessage;
use crate::kernel::region::Change;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The sender of the message of a due timer.
const TIMERS: &str = "host:schedule/timers";

impl State {
    /// Prepare: presence, movements, then the region map and the partitions.
    pub(crate) fn prepare(&mut self) {
        self.apply_added_keys();
        self.apply_presence();
        self.kick_unlisted();
        self.moves.clear();
        self.tick_melee();
        self.sync_attributes();
        self.apply_actions();
        self.publish_stances();
        self.publish_inventories();
        self.update_regions();
    }

    /// Lets plugins read what each player's body does and how it is.
    fn publish_stances(&self) {
        for (&entity, body) in &self.bodies {
            let Some(row) = self.worlds.client_of(entity) else {
                continue;
            };
            let vitals = self.vitals_of(entity);
            if row.stance != body.stance || row.vitals != vitals {
                self.worlds.set_client(entity, |row| {
                    row.stance = body.stance;
                    row.vitals = vitals;
                });
            }
        }
    }

    /// The region that the player of a handle is in, if it is in one.
    /// The region that holds a position of a world, if one does.
    pub(crate) fn region_at_point(&self, world: &str, at: [f64; 3]) -> Option<RegionKey> {
        #[allow(clippy::cast_possible_truncation, reason = "a position is in range")]
        let [x, z] = [at[0].floor() as i32, at[2].floor() as i32];
        self.parts.region_at(world, x, z)
    }

    pub(crate) fn region_of_handle(&self, player: Handle) -> Option<RegionKey> {
        let entity = self.handles.resolve(player)?;
        self.parts.region_of(entity).map(|(_, k)| *k)
    }

    /// Sets where a player is, in the kernel and in the component.
    pub(crate) fn set_position(&mut self, entity: EntityId, position: Position) {
        let world = self.members.get(&entity).map_or(
            Handle {
                slot: u32::MAX,
                generation: 0,
            },
            |w| self.handles.ensure_world(w),
        );
        let _ = self.store.set(entity, POSITION, &position.row(world));
        self.parts.place(entity, position);
    }

    /// Brings the region maps up to date and logs what changed.
    fn update_regions(&mut self) {
        for (world, chunks) in &mut self.chunks {
            if let Some(sections) = chunks.changed_circuit_sections() {
                self.parts.set_circuits(world, sections);
            }
        }
        let changes = self.parts.update(self.tick, &self.members);
        if !changes.is_empty() || self.parts.changed() {
            self.worlds.set_regions(self.parts.snapshot());
            self.store.touch_layout();
        }
        self.sync_copies(&changes);
        for (world, change) in changes {
            self.tee(|| format!("region {world} {change:?}"));
            let tick = self.tick;
            match &change {
                Change::Opened(k) => tracing::debug!(%world, key = %k, tick, "region opened"),
                Change::Closed(k) => {
                    self.drop_inbox(&world, *k);
                    tracing::debug!(%world, key = %k, tick, "region closed");
                }
                Change::Merged { into, from } => {
                    self.note_merge(&world, *into, from);
                    let from: Vec<String> = from.iter().map(ToString::to_string).collect();
                    tracing::info!(%world, into = %into, from = %from.join(","), tick, "regions merged");
                }
                Change::Split { from, into } => {
                    let keys: Vec<String> = into.iter().map(|(k, _)| k.to_string()).collect();
                    tracing::info!(%world, from = %from, into = %keys.join(","), tick, "region split");
                }
            }
        }
    }

    /// Remembers that regions merged, and moves the messages that wait for
    /// them to the region that took their place, in delivery order.
    fn note_merge(&mut self, world: &str, into: RegionKey, from: &[RegionKey]) {
        /// Merges remembered at most; older ones are forgotten.
        /// `ponytail:` a bounded map; a key older than this gets "no copy runs there".
        const REMEMBERED: usize = 65_536;
        for f in from {
            self.absorbed.insert((world.to_owned(), f.0), into.0);
            let moved: Vec<_> = self
                .inboxes
                .keys()
                .filter(|(_, w, r)| w == world && *r == f.0)
                .cloned()
                .collect();
            for key in moved {
                let Some(mut msgs) = self.inboxes.remove(&key) else {
                    continue;
                };
                let target = self.inboxes.entry((key.0, key.1, into.0)).or_default();
                target.append(&mut msgs);
                target.sort_by(|a, b| {
                    (&a.from, a.from_region, a.seq).cmp(&(&b.from, b.from_region, b.seq))
                });
            }
        }
        while self.absorbed.len() > REMEMBERED {
            self.absorbed.pop_first();
        }
    }

    /// A region closed: the messages that waited for it have nowhere to go.
    fn drop_inbox(&mut self, world: &str, key: RegionKey) {
        self.inboxes.retain(|(plugin, w, r), msgs| {
            let gone = w == world && *r == key.0;
            if gone && !msgs.is_empty() {
                tracing::warn!(%plugin, %world, region = %key, "{} bus messages dropped: the region closed", msgs.len());
            }
            !gone
        });
    }

    /// Puts a message in the inbox of each copy that a due timer is for: the copy of the
    /// instance or of the world, or every region copy of the world. A one-shot with no copy,
    /// as in a world with no players at region scope, waits for one.
    ///
    /// `ponytail:` a scan of the copies for each due timer; upgrade path: index them by
    /// plugin and world.
    fn deliver_timers(&mut self) {
        for (seq, ((plugin, world), name, last)) in (0..).zip(self.worlds.fire_timers()) {
            let copies = self.slots.iter().filter(|s| {
                s.on && s.id().as_str() == plugin && s.world.as_deref().unwrap_or_default() == world
            });
            let mut found = false;
            for slot in copies {
                found = true;
                let key = (
                    plugin.clone(),
                    world.clone(),
                    slot.region.map_or(0, |r| r.0),
                );
                self.inboxes.entry(key).or_default().push(BusMessage {
                    from: TIMERS.to_owned(),
                    from_region: None,
                    seq,
                    payload: name.clone().into_bytes(),
                });
            }
            if last && !found {
                self.worlds.retry_timer((plugin, world), name);
            }
        }
    }

    /// Events that a system call raised run in the next tick.
    pub(super) fn defer_raised(
        &mut self,
        i: usize,
        raised: Vec<crate::kernel::events::chain::Raise>,
    ) {
        let world = self
            .slots
            .get(i)
            .and_then(|s| s.world.clone())
            .unwrap_or_default();
        for r in raised {
            if self.catalog.definer(&r.event).is_some() {
                self.deferred.push(New {
                    event: r.event,
                    world: world.clone(),
                    region: r.region,
                    body: Body::Custom(r.payload),
                    reply: None,
                });
            }
        }
    }

    /// Calls each plugin copy that has queries, bus messages or a due timer, once.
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
            let key = (
                slot.manifest.id.to_string(),
                slot.world.clone().unwrap_or_default(),
                slot.region.map_or(0, |r| r.0),
            );
            let has_queries = !slot.manifest.queries.is_empty();
            // Bus messages reach world copies; database replies reach any copy.
            let messages = self.inboxes.remove(&key).unwrap_or_default();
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
                    self.defer_raised(i, raised);
                }
            }
        }
    }
}
