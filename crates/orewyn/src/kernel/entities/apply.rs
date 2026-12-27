//! The changes of entities that come from outside the tick.

use uuid::Uuid;

use super::{Entities, Entity, EntityOp, REMOVED, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::runner::Kernel;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl Kernel {
    /// Changes an entity at the end of the running tick.
    ///
    /// `ponytail:` not part of a replay record; the entity API of plugins records what it asks.
    pub fn entity(&self, op: EntityOp) {
        self.worlds.entity(op);
    }
}

impl Entities {
    pub(super) fn named(&mut self, uuid: Uuid) -> Option<(EntityId, &mut Entity)> {
        let id = *self.by_uuid.get(&uuid)?;
        self.all.get_mut(&id).map(|e| (id, e))
    }

    pub(super) fn get_off(&mut self, rider: EntityId) {
        let Some(vehicle) = self.all.get_mut(&rider).and_then(|e| e.vehicle.take()) else {
            return;
        };
        if let Some(v) = self.all.get_mut(&vehicle) {
            v.riders.retain(|&r| r != rider);
            self.rides_changed.push(vehicle);
        }
    }

    /// Takes `entity` off what it rides, and off it the riders that are not in `world`.
    pub(crate) fn part(&mut self, entity: EntityId, world: &str) {
        self.get_off(entity);
        let riders = self.all.get(&entity).map(|e| e.riders.clone());
        for rider in riders.unwrap_or_default() {
            if self.all.get(&rider).is_none_or(|r| r.world() != world) {
                self.get_off(rider);
            }
        }
    }

    /// Takes an entity to `world`. As in vanilla it gets off what it rides, and riders follow
    /// only within a world.
    pub(crate) fn move_to(&mut self, entity: EntityId, world: &str) {
        self.part(entity, world);
        self.all.move_to(entity, world);
    }

    /// Whether `rider` carries `other`, at any depth.
    fn carries(&self, rider: EntityId, other: EntityId) -> bool {
        rider == other
            || self
                .all
                .get(&rider)
                .is_some_and(|e| e.riders.iter().any(|&r| self.carries(r, other)))
    }

    pub(crate) fn ride(&mut self, rider: Uuid, vehicle: Option<Uuid>) {
        let Some((rider, seated)) = self.named(rider).map(|(id, e)| (id, e.world().clone())) else {
            return;
        };
        let Some(vehicle) = vehicle else {
            self.get_off(rider);
            return;
        };
        let Some((vehicle, world)) = self.named(vehicle).map(|(id, e)| (id, e.world().clone()))
        else {
            return;
        };
        if world != seated || self.carries(rider, vehicle) {
            return;
        }
        self.get_off(rider);
        if let Some(e) = self.all.get_mut(&rider) {
            e.vehicle = Some(vehicle);
        }
        if let Some(v) = self.all.get_mut(&vehicle) {
            v.riders.push(rider);
            self.rides_changed.push(vehicle);
        }
    }

    /// Adds an entity that the kernel makes itself.
    pub(crate) fn add(&mut self, id: EntityId, entity: Entity) {
        self.by_uuid.insert(entity.uuid, id);
        self.all.insert(id, entity);
    }

    /// Removes the entity of `id`; its riders get off.
    pub(super) fn remove(&mut self, id: EntityId) {
        for rider in self
            .all
            .get(&id)
            .map(|e| e.riders.clone())
            .unwrap_or_default()
        {
            self.get_off(rider);
        }
        self.get_off(id);
        self.knots.remove(&id);
        self.tags.forget(id);
        if let Ok(minds) = self.minds.get_mut() {
            minds.remove(&id);
        }
        if let Some(e) = self.all.remove(&id) {
            self.by_uuid.remove(&e.uuid);
            self.shots.remove(&id);
            if let Some(key) = &e.owner {
                self.owned.remove(key);
            }
        }
    }
}

impl State {
    /// Applies one change of an entity.
    pub(crate) fn apply_entity(&mut self, op: EntityOp) {
        match op {
            EntityOp::Spawn {
                world,
                uuid,
                kind,
                data,
                position,
            } => {
                let loaded = self.worlds.row(&world).is_some();
                let finite = position.iter().all(|v| v.is_finite());
                let Some(kind) = EntityKind::by_name(&kind).filter(|_| loaded && finite) else {
                    return;
                };
                if self.entities.by_uuid.contains_key(&uuid) {
                    return;
                }
                let id = self.staged.spawn(&mut self.store, &world);
                let mut entity = Entity::new(world, uuid, kind, position);
                entity.data = data;
                entity.steered = true;
                self.entities.add(id, entity);
                self.raise_entity(SPAWNED, id);
            }
            EntityOp::Move {
                uuid,
                position,
                rotation,
                on_ground,
            } => {
                if let Some((_, e)) = self.entities.named(uuid)
                    && position.iter().all(|v| v.is_finite())
                {
                    e.position = position;
                    e.rotation = rotation;
                    e.on_ground = on_ground;
                }
            }
            EntityOp::Push { uuid, velocity } => {
                if let Some((_, e)) = self.entities.named(uuid) {
                    e.velocity = velocity;
                    e.pushed = true;
                }
            }
            EntityOp::Drive { uuid, yaw, drive } => {
                if let Some((_, e)) = self.entities.named(uuid)
                    && let Some(body) = &mut e.living
                    && yaw.is_finite()
                {
                    e.rotation[0] = yaw;
                    body.drive = Some(drive);
                    (e.steered, e.head) = (true, None);
                }
            }
            EntityOp::Describe { uuid, metadata } => {
                if let Some((_, e)) = self.entities.named(uuid) {
                    e.describe(metadata);
                }
            }
            EntityOp::Ride { rider, vehicle } => self.entities.ride(rider, vehicle),
            EntityOp::Placed {
                world,
                uuid,
                change,
            } => self.edit_placed(&world, uuid, &change),
            EntityOp::Act { uuid, act } => self.apply_any_act(uuid, *act),
            EntityOp::Remove { uuid } => {
                if let Some(id) = self.entities.named(uuid).map(|(id, _)| id) {
                    self.remove_entity(id);
                }
            }
        }
    }

    /// Removes an entity for good: it died or was discarded. The points that it holds are free
    /// again and its scores end.
    pub(crate) fn remove_entity(&mut self, id: EntityId) {
        self.free_points(id);
        self.forget_scores(id);
        self.unload_entity(id);
    }

    /// Removes an entity that storage keeps, or whose world goes.
    pub(crate) fn unload_entity(&mut self, id: EntityId) {
        let world = self.entities.all.get(&id).map(|e| e.world().clone());
        let world = world.unwrap_or_default();
        self.throw_riders(id);
        self.release(id);
        self.raise_entity(REMOVED, id);
        if let Some(key) = self.entities.all.get(&id).and_then(|e| e.owner.clone()) {
            self.worlds.forget_entities(|k| *k == key);
        }
        self.entities.remove(id);
        self.vibrations.forget(id);
        self.staged.despawn(&mut self.store, &world, id);
        self.staged.release(&self.handles, &world, id);
    }

    /// Takes away the entities of a world that unloads.
    pub(crate) fn drop_entities(&mut self, world: &str, stored: bool) {
        let gone: Vec<EntityId> = self.entities.all.of(world).map(|(&id, _)| id).collect();
        for id in gone {
            // The world goes, so nothing is left to drop a lead into.
            self.forget_leash(id);
            if !stored {
                self.forget_scores(id);
            }
            self.unload_entity(id);
        }
        self.entities.all.forget(world);
    }
}
