//! What plugins read of the entities that they own.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::kernel::entities::Cube;
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{EntityKey, EntityView, EntityViews};

/// The key under which each entity is published.
pub(super) type Views = BTreeMap<EntityId, EntityKey>;

impl State {
    pub(super) fn publish_views(&mut self, changed: &[EntityId]) {
        let worlds = Arc::clone(&self.worlds);
        let mut published = std::mem::take(&mut self.reads.views);
        worlds.update_entities(|views| {
            // All that go first: a number may be in use again in the same tick.
            for id in changed {
                let now = self.viewed(*id).map(|(key, _)| key);
                if let Some(old) = published.get(id)
                    && now != Some(old)
                {
                    views.remove(old);
                    published.remove(id);
                }
            }
            for &id in changed {
                let Some((key, e)) = self.viewed(id) else {
                    continue;
                };
                if !views.get(key).is_some_and(|v| self.shows(v, id, e)) {
                    views.insert(key.clone(), Arc::new(self.view_of(id, e)));
                }
                published.entry(id).or_insert_with(|| key.clone());
            }
            debug_assert!(**views == self.all_views(), "a change was not published");
        });
        self.reads.views = published;
    }

    /// The entity that plugins read under its key, if `id` is one.
    fn viewed(&self, id: EntityId) -> Option<(&EntityKey, &Entity)> {
        let e = self.entities.all.get(&id)?;
        let key = e.owner.as_ref()?;
        e.kind.info()?;
        (self.entities.owned.get(key) == Some(&id)).then_some((key, e))
    }

    /// The health of a mob that no hit reached: its type's, by the world's native mobs.
    pub(in crate::kernel) fn health_of(&self, e: &Entity) -> Option<f32> {
        if let Some(health) = e.wounds.health {
            return Some(health);
        }
        if let Some(body) = &e.body {
            return Some(body.health);
        }
        if let Some(attributes) = e.attributes {
            return Some(attributes.health);
        }
        let mobs = self.chunks.get(e.world())?.providers.mobs.as_ref()?;
        let of_type = mobs.health(e.kind.info()?.name, e.tame.is_some())?;
        Some(Cube::of(e).map_or(of_type, Cube::health))
    }

    fn view_of(&self, id: EntityId, e: &Entity) -> EntityView {
        EntityView {
            kind: e
                .kind
                .info()
                .map_or_else(String::new, |k| k.name.to_owned()),
            position: e.position,
            rotation: e.rotation,
            components: self
                .store
                .rows_of(id)
                .map(|(name, row)| (name.to_owned(), row.to_vec()))
                .collect(),
            values: e.values.clone(),
            velocity: e.velocity,
            on_ground: e.on_ground,
            health: self.health_of(e),
        }
    }

    /// Whether `view` still is [`State::view_of`] the entity, without the copies.
    fn shows(&self, view: &EntityView, id: EntityId, e: &Entity) -> bool {
        let rows = view
            .components
            .iter()
            .map(|(name, row)| (name.as_str(), row.as_slice()));
        e.kind.info().is_some_and(|k| k.name == view.kind)
            && view.position.map(f64::to_bits) == e.position.map(f64::to_bits)
            && view.rotation.map(f32::to_bits) == e.rotation.map(f32::to_bits)
            && view.velocity.map(f64::to_bits) == e.velocity.map(f64::to_bits)
            && view.on_ground == e.on_ground
            && view.values == e.values
            && view.health.map(f32::to_bits) == self.health_of(e).map(f32::to_bits)
            && rows.eq(self.store.rows_of(id))
    }

    /// Every view, built from nothing: what the published map must hold.
    fn all_views(&self) -> EntityViews {
        let owned = self.entities.owned.values();
        owned
            .filter_map(|&id| {
                let (key, e) = self.viewed(id)?;
                Some((key.clone(), Arc::new(self.view_of(id, e))))
            })
            .collect()
    }
}
