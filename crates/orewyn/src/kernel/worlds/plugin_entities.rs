//! What plugins ask about their entities, what they read of them, and how
//! many each may have ([ADR i0194](../../../../docs/adr/i0194-plugin-entities.md)).

use std::collections::BTreeMap;

use crate::model::Metadata;
use crate::plugin::contracts::Handle;
use orewyn_shared::world::mobs::MobState;
use orewyn_shared::world::physics::Drive;

use super::{EntityTarget, Op, Sender, Worlds, lock_err};

/// Names an entity of a plugin.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EntityKey {
    /// The plugin that spawned it.
    pub plugin: String,
    /// The world it is in.
    pub world: String,
    /// The plugin's number for it, one for each entity of a world.
    pub number: u32,
}

/// What happens to an entity of a plugin.
#[derive(Debug, Clone, PartialEq)]
pub enum EntityChange {
    /// It appears.
    Spawn {
        /// Its type, without `minecraft:`.
        kind: String,
        /// Where it is.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
        /// What can be hurt of it, for a mob.
        body: Option<orewyn_shared::world::MobBody>,
    },
    /// It is somewhere else.
    Teleport {
        /// Where it is.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
    },
    /// What steers it, when it is a mob that walks.
    Drive {
        /// Where it faces, in degrees.
        yaw: f32,
        /// The inputs, speed and jump.
        drive: Drive,
    },
    /// It goes.
    Remove,
    /// Values of its synchronised data are set.
    Describe {
        /// The type that the values were checked against.
        kind: String,
        /// The values.
        metadata: Vec<Metadata>,
    },
    /// A component of it is set.
    Attach {
        /// The component ID.
        component: String,
        /// Its row.
        data: Vec<u8>,
    },
    /// A component of it goes.
    Detach {
        /// The component ID.
        component: String,
    },
}

/// What a plugin reads of one of its entities.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityView {
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Where it is.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Its components.
    pub components: BTreeMap<String, Vec<u8>>,
    /// What plugins store on it.
    pub values: Vec<u8>,
    /// Its velocity, in blocks a tick.
    pub velocity: [f64; 3],
    /// Whether it stands on a block.
    pub on_ground: bool,
    /// Its health; `None` for a type that has none.
    pub health: Option<f32>,
}

impl Worlds {
    pub(super) fn entity_key(
        &self,
        by: &Sender<'_>,
        world: Handle,
        number: u32,
    ) -> Result<EntityKey, String> {
        let world = self
            .handles
            .resolve_world(world)
            .ok_or("not a live world handle")?;
        Ok(EntityKey {
            plugin: by.plugin.to_owned(),
            world,
            number,
        })
    }

    /// Asks for a change of an entity of a plugin.
    ///
    /// # Errors
    ///
    /// A handle that is not a world, a world that does not exist yet, a spawn
    /// with a number in use or over [`Worlds::max_entities`], or a change of
    /// an entity that is not there.
    pub fn change_entity(
        &self,
        by: &Sender<'_>,
        world: Handle,
        number: u32,
        change: EntityChange,
    ) -> Result<(), String> {
        let key = self.entity_key(by, world, number)?;
        let loaded = self.row(&key.world).is_some();
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let there = q.entities.kinds.contains_key(&key);
        match &change {
            EntityChange::Spawn { kind, .. } => {
                if !loaded && !q.pending.contains_key(&key.world) {
                    return Err("unavailable in this world: it is not loaded".to_owned());
                }
                if there {
                    return Err(format!("entity {number} is in this world already"));
                }
                let most = self.max_entities();
                if !q.entities.room(&key.plugin, most) {
                    return Err(format!("a plugin has at most {most} entities"));
                }
                q.entities.insert(key.clone(), kind.clone());
                // Not what an entity that had the number before held.
                let owned = EntityTarget::Owned(key.clone());
                q.data.entities.insert(owned, Vec::new());
            }
            EntityChange::Remove => {
                q.entities.remove(&key);
            }
            _ if !there => return Err(format!("no entity {number} in this world")),
            _ => {}
        }
        Self::push_locked(&mut q, by, Op::PluginEntity { key, change });
        Ok(())
    }

    /// The type of an entity of a plugin, as spawned or asked for.
    ///
    /// # Errors
    ///
    /// A handle that is not a world, or no entity of this number.
    pub fn entity_kind(
        &self,
        by: &Sender<'_>,
        world: Handle,
        number: u32,
    ) -> Result<String, String> {
        let key = self.entity_key(by, world, number)?;
        let q = self.queue.lock().map_err(|_| lock_err())?;
        let kind = q.entities.kinds.get(&key).cloned();
        kind.ok_or_else(|| format!("no entity {number} in this world"))
    }

    /// What `read` makes of an entity of a plugin, as the last tick left it.
    ///
    /// # Errors
    ///
    /// A handle that is not a world.
    pub fn read_entity<T>(
        &self,
        by: &Sender<'_>,
        world: Handle,
        number: u32,
        read: impl FnOnce(Option<&EntityView>) -> T,
    ) -> Result<T, String> {
        let key = self.entity_key(by, world, number)?;
        let views = self.entity_views.read().map_err(|_| lock_err())?;
        Ok(read(views.get(&key)))
    }

    /// Every entity of the plugin in a world, as the last tick left it, by its number.
    ///
    /// # Errors
    ///
    /// A handle that is not a world.
    pub fn read_entities(&self, by: &Sender<'_>, world: Handle) -> Result<Vec<MobState>, String> {
        let first = self.entity_key(by, world, 0)?;
        let last = EntityKey {
            number: u32::MAX,
            ..first.clone()
        };
        let views = self.entity_views.read().map_err(|_| lock_err())?;
        let states = views.range(first..=last).map(|(key, v)| MobState {
            number: key.number,
            kind: v.kind.clone(),
            position: v.position,
            rotation: v.rotation,
            velocity: v.velocity,
            on_ground: v.on_ground,
            health: v.health,
            components: v.components.clone().into_iter().collect(),
        });
        Ok(states.collect())
    }

    /// Replaces what plugins read of their entities.
    pub(crate) fn publish_entities(&self, views: BTreeMap<EntityKey, EntityView>) {
        if let Ok(mut v) = self.entity_views.write() {
            *v = views;
        }
    }

    /// Counts an entity that the spawn cycle made for a plugin, so that the plugin may
    /// change it. Returns whether the number is free and the plugin has room for it.
    pub(crate) fn adopt_entity(&self, key: &EntityKey, kind: &str) -> bool {
        let Ok(mut q) = self.queue.lock() else {
            return false;
        };
        if !q.entities.room(&key.plugin, self.max_entities()) || q.entities.kinds.contains_key(key)
        {
            return false;
        }
        q.entities.insert(key.clone(), kind.to_owned());
        true
    }

    /// Whether a live entity or a waiting spawn has the number of `key`.
    pub(crate) fn number_taken(&self, key: &EntityKey) -> bool {
        self.queue
            .lock()
            .is_ok_and(|q| q.entities.kinds.contains_key(key))
    }

    /// Stops counting the entities that are gone.
    pub(crate) fn forget_entities(&self, gone: impl Fn(&EntityKey) -> bool) {
        if let Ok(mut q) = self.queue.lock() {
            q.entities.retain(|k| !gone(k));
        }
    }
}
