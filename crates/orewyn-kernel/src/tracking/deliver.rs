//! Runs the tracker of each world and turns its report into what each client is told.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::{EntitySpawn, EntityUpdate, Metadata, Tracked};
use orewyn_shared::world::ChunkPos;

use super::outbox::{Numbers, Outbox};
use super::scene::Scene;
use super::source::Source;
use crate::kernel::entity_tracking::{Entry, Report, Sent, Tracker, Update, Watcher};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The clients that must be told again who rides a vehicle, by vehicle.
pub(super) type Reseat = BTreeMap<EntityId, BTreeSet<EntityId>>;

impl State {
    pub(super) fn deliver(&mut self, scenes: BTreeMap<String, Scene>, out: &mut Outbox) {
        let mut changed: BTreeSet<EntityId> = self.entities.rides_changed.drain(..).collect();
        changed.append(&mut self.entities.riding.changed);
        let mut trackers = std::mem::take(&mut self.tracking.trackers);
        // Before the trackers run: the pickup goes ahead of the removal.
        for c in self.entities.drops.collected.drain(..) {
            let Some(tracker) = trackers.get(&c.world) else {
                continue;
            };
            // A client is not told that someone it does not see took the item.
            let collector = self.players.get(&c.collector);
            for &client in tracker.watchers(c.entity) {
                if collector.is_some_and(|&e| self.tracking.hidden.hides(client, e)) {
                    continue;
                }
                out.first(client).push(Tracked::Collect {
                    item: c.entity.0,
                    collector: c.collector,
                    amount: c.amount,
                });
            }
        }
        for (world, id, event) in self.tracking.statuses.drain(..) {
            let watchers = trackers
                .get(&world)
                .into_iter()
                .flat_map(|t| t.watchers(id));
            for &client in watchers {
                out.first(client).push(Tracked::Status { id: id.0, event });
            }
        }
        for (world, id) in std::mem::take(&mut self.tracking.builds) {
            let states = self.mount_states(id);
            let watchers = trackers
                .get(&world)
                .into_iter()
                .flat_map(|t| t.watchers(id));
            for &client in watchers.filter(|_| !states.is_empty()) {
                out.then(client, Tracked::Attributes(id.0, states.clone()));
            }
        }
        let mut told = Vec::new();
        for (world, scene) in scenes {
            let entities = scene.sources.iter();
            let entities = entities.filter(|(_, s)| matches!(s, Source::Entity));
            told.extend(entities.map(|(&id, _)| id));
            let tracker = trackers.entry(world.clone()).or_default();
            let report = self.run_tracker(&world, tracker, &scene);
            let mut reseat = Reseat::new();
            let numbers = out.numbered(&scene.watchers, report);
            for entry in report.entries() {
                self.tell(&scene, (report, entry), &numbers, out, &mut reseat);
            }
            let appeared = super::leashes::appeared(report);
            self.seat(&scene, tracker, &changed, &reseat, out);
            self.tell_leashes(&scene, tracker, &appeared, out);
            self.tracking.bodies.tell(&scene, tracker, out);
            self.tell_npcs(&world, tracker, out);
            if scene.entities.is_empty() {
                trackers.remove(&world);
            }
        }
        self.npcs_told();
        self.tracking.trackers = trackers;
        self.entities.leashes_changed.clear();
        for id in told {
            if let Some(e) = self.entities.all.get_mut_in_place(&id) {
                e.changed.clear();
            }
        }
    }

    /// A client sees an entity of a chunk world only when it has the entity's chunk.
    fn run_tracker<'t>(&self, world: &str, tracker: &'t mut Tracker, scene: &Scene) -> &'t Report {
        let chunked = self.chunks.contains_key(world);
        tracker.set_range_percent(self.commands.access.live().world.entity_broadcast_range());
        let spectates = |w: &Watcher| scene.hidden.contains(&w.id);
        tracker.tick_where(&scene.entities, &scene.watchers, |w, e| {
            // As vanilla: nobody sees a spectator that views through an entity.
            if self.cameras.contains_key(&e.id) {
                return false;
            }
            if scene.hidden.contains(&e.id) && !spectates(w) {
                return false;
            }
            // Gone for one pass, so that the client makes it again with its new profile.
            if self.tracking.hidden.hides(w.id, e.id)
                || self.tracking.profiles.redraws(e.id)
                || self.tracking.disguises.redraws(w.id, e.id)
            {
                return false;
            }
            #[allow(
                clippy::cast_possible_truncation,
                reason = "a block coordinate; saturates"
            )]
            let chunk =
                ChunkPos::of_block(e.position[0].floor() as i32, e.position[2].floor() as i32);
            !chunked
                || self
                    .streams
                    .get(&w.id)
                    .is_some_and(|s| s.sees(world, chunk))
        })
    }

    /// The news of one entity: its spawn, its update, its removal.
    fn tell(
        &self,
        scene: &Scene,
        (report, entry): (&Report, &Entry),
        numbers: &Numbers,
        out: &mut Outbox,
        reseat: &mut Reseat,
    ) {
        let id = entry.entity;
        let source = scene.sources.get(&id);
        let spawn = entry
            .spawn
            .and_then(|sent| self.spawn_of(id, source?, sent));
        if let Some(spawn) = spawn {
            let ridden = self.entities.all.get(&id);
            let vehicle = ridden
                .and_then(|e| e.vehicle.or_else(|| (!e.riders.is_empty()).then_some(id)))
                .or_else(|| self.entities.riding.vehicle_of(id))
                .or_else(|| (!self.entities.riding.riders(id).is_empty()).then_some(id));
            let slots = self.slots_seen(id, source);
            let spawn = Arc::new(spawn);
            for &client in report.appeared(entry) {
                out.then(client, Tracked::Spawn(Arc::clone(&spawn)));
                let states = self.mount_states(id);
                if !states.is_empty() {
                    out.then(client, Tracked::Attributes(id.0, states));
                }
                if !slots.is_empty() {
                    let slots = slots.clone();
                    out.then(client, Tracked::Equipment { id: id.0, slots });
                }
                if let Some(vehicle) = vehicle {
                    reseat.entry(vehicle).or_default().insert(client);
                }
            }
        }
        if let Some(update) = entry.update {
            let update = Arc::new(update_of(id, update, self.changes_of(id, source)));
            for (&client, &place) in report.viewers(entry).iter().zip(report.places(entry)) {
                let update = Tracked::Update(Arc::clone(&update));
                out.then_numbered(numbers.at(place), client, update);
            }
        }
        for &client in report.disappeared(entry) {
            out.first(client).push(Tracked::Despawn(id.0));
        }
    }

    fn spawn_of(&self, id: EntityId, source: &Source, sent: Sent) -> Option<EntitySpawn> {
        let (uuid, look) = self.look(id, source)?;
        Some(EntitySpawn {
            id: id.0,
            uuid,
            look,
            position: sent.position,
            yaw: sent.yaw,
            pitch: sent.pitch,
            head_yaw: sent.head_yaw,
            velocity: sent.velocity,
        })
    }

    /// The values that changed, for an update that sends metadata.
    fn changes_of(&self, id: EntityId, source: Option<&Source>) -> Vec<Metadata> {
        if let Some(Source::Npc(_, npc)) = source {
            return npc.look.metadata(npc.sneaking);
        }
        if let Some(stance) = source.and_then(Source::stance) {
            return stance.metadata();
        }
        if let Some(Source::Vehicle(_, _, metadata)) = source {
            return metadata.clone();
        }
        self.entities.all.get(&id).map_or_else(Vec::new, |e| {
            let changed = |(index, _): &&Metadata| e.changed.contains(index);
            e.metadata.iter().filter(changed).cloned().collect()
        })
    }
}

fn update_of(id: EntityId, update: Update, metadata: Vec<Metadata>) -> EntityUpdate {
    EntityUpdate {
        id: id.0,
        velocity: update.velocity,
        movement: update.movement,
        head_yaw: update.head_yaw,
        metadata: if update.metadata {
            metadata
        } else {
            Vec::new()
        },
    }
}
