//! The entities that plugins spawn, and the events of every entity
//! ([ADR-0265](../../../../docs/adr/ADR-0265-plugin-entities.md)).

use crate::kernel::blocks::sweeps::{Mover, forget};
use orewyn_contracts::logs::{self, Quote};
use orewyn_shared::world::MobBody;
use uuid::Uuid;

use super::Entity;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::plugin_input::{EventEntity, WorldEvent};
use crate::kernel::reads::Spawned;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{EntityChange, EntityKey};
use orewyn_contracts::contracts::Handle;

/// The event of an entity appearing.
pub(crate) const SPAWNED: &str = "orewyn:world/entity-spawned";
/// The event of an entity going.
pub(crate) const REMOVED: &str = "orewyn:world/entity-removed";

/// The same on every instance and in every replay: the store gives each
/// entity its own ID.
fn uuid_of(key: &EntityKey, id: EntityId) -> Uuid {
    let owner = format!("{}\0{}\0entity", key.plugin, key.world);
    let hash = crate::model::hash_bytes(owner.as_bytes());
    let mut bytes = Uuid::from_u64_pair(hash, id.0).into_bytes();
    bytes[6] = 0x80 | (bytes[6] & 0x0f);
    bytes[8] = 0x80 | (bytes[8] & 0x3f);
    Uuid::from_bytes(bytes)
}

impl State {
    /// Tells the plugins that hear it that an entity appeared or goes.
    pub(crate) fn raise_entity(&mut self, event: &'static str, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        if e.kind.info().is_none() {
            return;
        }
        if event == SPAWNED {
            self.entities
                .spawned
                .extend(Spawned::of(&self.worlds, id, e));
        }
        if !self.watched(event) {
            return;
        }
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        self.pending_events.push(WorldEvent {
            event,
            // No player: a handle that is never live.
            player: Handle {
                slot: u32::MAX,
                generation: 0,
            },
            world: e.world().clone(),
            other: String::new(),
            entity: event_entity(e),
            chunk: None,
        });
    }

    fn spawn_owned(
        &mut self,
        key: EntityKey,
        kind: &str,
        (position, rotation): ([f64; 3], [f32; 2]),
        body: Option<MobBody>,
    ) {
        let loaded = self.worlds.row(&key.world).is_some();
        let Some(kind) = EntityKind::by_name(kind).filter(|_| loaded) else {
            self.worlds.forget_entities(|k| *k == key);
            return;
        };
        let id = self.staged.spawn(&mut self.store, &key.world);
        let mut entity = Entity::new(key.world.clone(), uuid_of(&key, id), kind, position);
        entity.rotation = rotation;
        entity.owner = Some(key.clone());
        entity.body = body.map(Box::new);
        self.entities.owned.insert(key, id);
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
    }

    /// Applies one change that a plugin asked for.
    pub(crate) fn apply_plugin_entity(&mut self, key: EntityKey, change: EntityChange) {
        if !self.plugin_runs(&key.plugin) {
            return;
        }
        if let EntityChange::Spawn {
            kind,
            position,
            rotation,
            body,
        } = change
        {
            self.spawn_owned(key, &kind, (position, rotation), body);
            return;
        }
        let Some(&id) = self.entities.owned.get(&key) else {
            return;
        };
        match change {
            EntityChange::Teleport { position, rotation } => {
                if let Some(e) = self.entities.all.get_mut(&id) {
                    e.position = position;
                    e.rotation = rotation;
                    forget(self.chunks.values_mut(), Mover::Entity(id));
                    // It may be in another region now, which queries see.
                    self.store.touch_layout();
                }
            }
            EntityChange::Drive { yaw, drive } => {
                if let Some(e) = self.entities.all.get_mut(&id)
                    && let Some(body) = &mut e.living
                {
                    e.rotation[0] = yaw;
                    body.drive = Some(drive);
                }
            }
            EntityChange::Remove => self.remove_entity(id),
            EntityChange::Describe { kind, metadata } => {
                // Another region may have put another type under the number.
                let same = |e: &&mut Entity| e.kind.info().is_some_and(|k| k.name == kind);
                if let Some(e) = self.entities.all.get_mut(&id).filter(same) {
                    e.describe(metadata);
                }
            }
            EntityChange::Attach { component, data } => {
                if let Err(e) = self.store.set(id, &component, &data)
                    && let Some(e) = logs::quote(&key.plugin, Quote::Refusal, e)
                {
                    tracing::warn!(
                        plugin.id = %key.plugin,
                        exception.message = %e,
                        "attach refused"
                    );
                }
            }
            EntityChange::Detach { component } => self.store.unset(id, &component),
            EntityChange::Spawn { .. } => {}
        }
    }

    /// Takes away every entity of a plugin that stops running.
    pub(crate) fn drop_entities_of(&mut self, plugin: &str) {
        let of_plugin = |(k, &id): (&EntityKey, &EntityId)| (k.plugin == plugin).then_some(id);
        let gone: Vec<EntityId> = self.entities.owned.iter().filter_map(of_plugin).collect();
        for id in gone {
            self.remove_entity(id);
        }
        self.worlds.forget_entities(|k| k.plugin == plugin);
    }
}

/// How events name an entity; none for one whose type is not known.
pub(crate) fn event_entity(e: &Entity) -> Option<EventEntity> {
    let owner = e.owner.as_ref();
    let (plugin, number) = owner.map_or_else(Default::default, |k| (k.plugin.clone(), k.number));
    Some(EventEntity {
        kind: e.kind.info()?.name.to_owned(),
        plugin,
        number,
        uuid: e.uuid.as_u128(),
        position: e.position,
    })
}
