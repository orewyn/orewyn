//! Makes an entity of the running world from what a chunk holds.

use orewyn_shared::world::{ChunkPos, SavedEntity, SavedOwner};
use uuid::Uuid;

use super::record::is_mob;
use crate::kernel::chunks::chunk_of;
use crate::kernel::drops::{CONTENT, Content, Loose};
use crate::kernel::entities::{Entity, Kept, Natural, SPAWNED, living_size};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::EntityKey;
use crate::model::{
    EffectInstance, Metadata, MetadataValue, is_display_or_interaction, stored_flag,
};

impl State {
    /// Adds a stored entity and its riders to a world. `at` is the chunk that stored it;
    /// `None` for a rider.
    ///
    /// # Errors
    ///
    /// The kernel does not run it: `Some` of it if the chunk is to keep it, `None` if a
    /// live entity has taken its place.
    pub(crate) fn revive_entity(
        &mut self,
        world: &str,
        at: Option<ChunkPos>,
        saved: SavedEntity,
    ) -> Result<EntityId, Option<Box<SavedEntity>>> {
        let [x, y, z] = saved.position;
        let here =
            [x, y, z].iter().all(|v| v.is_finite()) && at.is_none_or(|p| chunk_of(x, z) == p);
        let kind = EntityKind::by_name(&saved.kind).filter(|_| here);
        // One that another program wrote is run when the kernel knows how.
        let known = saved.state.is_some()
            || saved.loose.is_some()
            || saved.shot.is_some()
            || is_mob(&saved.kind)
            || is_display_or_interaction(&saved.kind);
        let Some(kind) = kind.filter(|_| known) else {
            return Err(Some(Box::new(saved)));
        };
        let loose = match &saved.loose {
            Some(loose) => match self.revive_loose(loose) {
                Some(loose) => Some(loose),
                None => return Err(Some(Box::new(saved))),
            },
            None => None,
        };
        let shot = match &saved.shot {
            Some(_) => match self.revive_shot(&saved) {
                Some(shot) => Some(shot),
                None => return Err(Some(Box::new(saved))),
            },
            None => None,
        };
        let owner = saved.state.as_ref().and_then(|s| s.owner.as_ref());
        let key = owner.map(|o| EntityKey {
            plugin: o.plugin.clone(),
            world: world.to_owned(),
            number: o.number,
        });
        if let (Some(owner), Some(key)) = (owner, &key) {
            if !self.can_restore(owner) {
                return Err(Some(Box::new(saved)));
            }
            if !self.worlds.adopt_entity(key, &saved.kind) {
                return Err(None);
            }
        }
        let id = self.staged.spawn(&mut self.store, world);
        let mut entity = Entity::new(
            world.to_owned(),
            self.free_uuid(saved.uuid, id),
            kind,
            saved.position,
        );
        restore(&mut entity, &saved, loose);
        self.show_stored(&mut entity, &saved);
        entity.fit_body();
        entity.gear = self.gear_of(&saved.kind, &saved.nbt);
        if let Some((shot, told)) = shot {
            entity.metadata.extend(told);
            entity.velocity = shot.velocity();
            entity.shot = Some(shot);
        }
        let body = saved.state.as_ref().and_then(|s| s.owner.as_ref());
        entity.body = body.and_then(|o| o.body.clone()).map(Box::new);
        if let Some(key) = key {
            entity.owner = Some(key.clone());
            self.entities.owned.insert(key, id);
        }
        let owner = saved.state.iter().flat_map(|s| &s.owner);
        for (name, _, row) in owner.flat_map(|o| &o.components) {
            if let Err(e) = self.staged.set(&mut self.store, world, (id, name), row) {
                tracing::warn!(
                    minecraft.entity.component = name,
                    exception.message = %e,
                    "a saved component is not restored"
                );
            }
        }
        self.entities.tags.load(id, &saved.tags);
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        if let Some(fence) = saved.leash {
            self.tie_again(world, id, fence);
        }
        self.revive_riders(world, id, saved.passengers);
        Ok(id)
    }

    /// Adds what the stored NBT says about its looks to what it shows, for one that
    /// another program wrote. What the running world saved itself stays, but for a display
    /// that no plugin owns: its NBT names blocks, which an update numbers anew.
    pub(super) fn show_stored(&self, entity: &mut Entity, saved: &SavedEntity) {
        let Ok(items) = self.worlds.item_data() else {
            return;
        };
        let Some(format) = items.format.clone() else {
            return;
        };
        if saved.nbt.is_empty() {
            return;
        }
        let blocks = self.worlds.block_registry();
        let display = format.display(&items.table, blocks.as_deref(), &saved.kind, &saved.nbt);
        let looks = format.appearance(&saved.kind, &saved.nbt);
        for (index, value) in looks {
            if !entity.metadata.iter().any(|(i, _)| *i == index) {
                entity.metadata.push((index, value));
            }
        }
        let owned = saved.state.as_ref().is_some_and(|s| s.owner.is_some());
        for (index, value) in display {
            if !owned {
                entity.metadata.retain(|(i, _)| *i != index);
            }
            if !entity.metadata.iter().any(|(i, _)| *i == index) {
                entity.metadata.push((index, value));
            }
        }
    }

    fn revive_riders(&mut self, world: &str, vehicle: EntityId, riders: Vec<SavedEntity>) {
        let Some(carrier) = self.entities.all.get(&vehicle).map(|e| e.uuid) else {
            return;
        };
        let mut dormant = Vec::new();
        for rider in riders {
            match self.revive_entity(world, None, rider) {
                Ok(id) => {
                    if let Some(uuid) = self.entities.all.get(&id).map(|e| e.uuid) {
                        self.entities.ride(uuid, Some(carrier));
                    }
                }
                Err(kept) => dormant.extend(kept.map(|k| *k)),
            }
        }
        if let Some(kept) = self
            .entities
            .all
            .get_mut(&vehicle)
            .and_then(|e| e.kept.as_mut())
        {
            kept.passengers = dormant;
        }
    }

    /// Whether a plugin that runs has every component of the entity, at the same version.
    fn can_restore(&self, owner: &SavedOwner) -> bool {
        self.plugin_runs(&owner.plugin)
            && owner
                .components
                .iter()
                .all(|(name, version, _)| self.component_version(name) == Some(*version))
    }

    /// The stored UUID, or a new one when a live entity has it, as in a second copy of a
    /// template.
    pub(crate) fn free_uuid(&self, stored: [u8; 16], id: EntityId) -> Uuid {
        let mut uuid = Uuid::from_bytes(stored);
        while self.entities.find(uuid).is_some() {
            let hash = crate::model::hash_bytes(uuid.as_bytes());
            let mut bytes = Uuid::from_u64_pair(hash, id.0).into_bytes();
            bytes[6] = 0x80 | (bytes[6] & 0x0f);
            bytes[8] = 0x80 | (bytes[8] & 0x3f);
            uuid = Uuid::from_bytes(bytes);
        }
        uuid
    }
}

/// Gives a new entity what was stored.
pub(super) fn restore(entity: &mut Entity, saved: &SavedEntity, loose: Option<Loose>) {
    entity.velocity = saved.motion;
    entity.rotation = saved.rotation;
    entity.on_ground = saved.on_ground;
    entity.no_ai = stored_flag(&saved.nbt, "NoAI");
    entity.kept = Some(Box::new(Kept {
        nbt: saved.nbt.clone(),
        passengers: Vec::new(),
    }));
    if let Some(state) = &saved.state {
        entity.data = state.data;
        entity.values.clone_from(&state.values);
        entity.steered = state.steered;
        let synced: Vec<Metadata> = serde_json::from_slice(&state.synced).unwrap_or_default();
        entity.metadata = synced;
    }
    if let Some(loose) = &loose {
        let value = match &loose.content {
            Content::Item(stack) => MetadataValue::Item(stack.clone()),
            Content::Orb(value) => MetadataValue::Int(i32::try_from(*value).unwrap_or(i32::MAX)),
        };
        entity.metadata.push((CONTENT, value));
    }
    entity.loose = loose;
    if saved.life.is_baby() {
        // Its box and what clients see follow its age.
        entity.grown_to(saved.life);
    }
    entity.life = saved.life;
    if let Some(tame) = saved.tame {
        entity.tamed(tame);
    }
    entity.wounds.health = saved.health.filter(|h| *h > 0.0);
    for effect in saved.effects.iter().filter_map(EffectInstance::of_saved) {
        entity.wounds.effects.add(effect);
    }
    entity.wounds.absorption = saved.absorption;
    // A mob that another program wrote despawns as vanilla's would, unless it is persistent.
    entity.natural = match &saved.state {
        Some(state) => state.natural.map(|n| Natural {
            width: n.size[0],
            height: n.size[1],
            category: n.category,
            age: n.age,
            idle: n.idle,
        }),
        None => living_size(&saved.kind)
            .filter(|_| !saved.persistent && is_mob(&saved.kind))
            .map(|(width, height, _)| Natural {
                width: width.into(),
                height: height.into(),
                category: None,
                age: 0,
                idle: 0,
            }),
    };
}
