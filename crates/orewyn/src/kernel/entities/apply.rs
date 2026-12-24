//! The changes of entities that come from outside the tick.

use crate::model::Metadata;
use uuid::Uuid;

use super::{Entities, Entity, REMOVED, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::runner::Kernel;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// One change of an entity, applied at the end of a tick. The caller names entities by UUID.
#[derive(Debug, Clone, PartialEq)]
pub enum EntityOp {
    /// A new entity. Nothing happens when the UUID is taken or the type is unknown.
    Spawn {
        /// The world ID.
        world: String,
        /// Its UUID.
        uuid: Uuid,
        /// Its type, without `minecraft:`.
        kind: String,
        /// The extra number of its spawn packet, such as a block state.
        data: i32,
        /// Where it is.
        position: [f64; 3],
    },
    /// Put an entity somewhere: a move or a teleport, which tracking tells apart by distance.
    Move {
        /// Which.
        uuid: Uuid,
        /// Where it is.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
        /// Whether it stands on the ground.
        on_ground: bool,
    },
    /// Give an entity a velocity, in blocks per tick.
    Push {
        /// Which.
        uuid: Uuid,
        /// The velocity.
        velocity: [f64; 3],
    },
    /// Set values of its synchronised data.
    Describe {
        /// Which.
        uuid: Uuid,
        /// The values.
        metadata: Vec<Metadata>,
    },
    /// Let an entity ride another, or get off with `None`.
    Ride {
        /// The rider.
        rider: Uuid,
        /// What it rides.
        vehicle: Option<Uuid>,
    },
    /// Take an entity away. Its riders get off.
    Remove {
        /// Which.
        uuid: Uuid,
    },
}

impl Kernel {
    /// Changes an entity at the end of the running tick.
    ///
    /// `ponytail:` not part of a replay record; the entity API of plugins records what it asks.
    pub fn entity(&self, op: EntityOp) {
        self.worlds.entity(op);
    }
}

impl Entities {
    fn named(&mut self, uuid: Uuid) -> Option<(EntityId, &mut Entity)> {
        let id = *self.by_uuid.get(&uuid)?;
        self.all.get_mut(&id).map(|e| (id, e))
    }

    fn get_off(&mut self, rider: EntityId) {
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
            if self.all.get(&rider).is_none_or(|r| r.world != world) {
                self.get_off(rider);
            }
        }
    }

    /// Whether `rider` carries `other`, at any depth.
    fn carries(&self, rider: EntityId, other: EntityId) -> bool {
        rider == other
            || self
                .all
                .get(&rider)
                .is_some_and(|e| e.riders.iter().any(|&r| self.carries(r, other)))
    }

    fn ride(&mut self, rider: Uuid, vehicle: Option<Uuid>) {
        let Some((rider, seated)) = self.named(rider).map(|(id, e)| (id, e.world.clone())) else {
            return;
        };
        let Some(vehicle) = vehicle else {
            self.get_off(rider);
            return;
        };
        let Some((vehicle, world)) = self.named(vehicle).map(|(id, e)| (id, e.world.clone()))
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
        if let Some(e) = self.all.remove(&id) {
            self.by_uuid.remove(&e.uuid);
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
                let id = self.store.spawn();
                let mut entity = Entity::new(world, uuid, kind, position);
                entity.data = data;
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
            EntityOp::Describe { uuid, metadata } => {
                if let Some((_, e)) = self.entities.named(uuid) {
                    for (index, value) in metadata {
                        e.metadata.retain(|(i, _)| *i != index);
                        e.metadata.push((index, value));
                        e.changed.push(index);
                    }
                }
            }
            EntityOp::Ride { rider, vehicle } => self.entities.ride(rider, vehicle),
            EntityOp::Remove { uuid } => {
                if let Some(id) = self.entities.named(uuid).map(|(id, _)| id) {
                    self.remove_entity(id);
                }
            }
        }
    }

    pub(crate) fn remove_entity(&mut self, id: EntityId) {
        self.raise_entity(REMOVED, id);
        if let Some(key) = self.entities.all.get(&id).and_then(|e| e.owner.clone()) {
            self.worlds.forget_entities(|k| *k == key);
        }
        self.entities.remove(id);
        self.store.despawn(id);
        self.handles.release(id);
    }

    /// Takes away the entities of a world that unloads.
    pub(crate) fn drop_entities(&mut self, world: &str) {
        let of_world = |(&id, e): (&EntityId, &Entity)| (e.world == world).then_some(id);
        let gone: Vec<EntityId> = self.entities.all.iter().filter_map(of_world).collect();
        for id in gone {
            self.remove_entity(id);
        }
    }
}
