//! What is saved of an entity of the running world.

use orewyn_shared::world::{SavedEntity, SavedLoose, SavedNatural, SavedOwner, SavedState};

use super::exposure;
use crate::kernel::drops::{CONTENT, Content, Loose};
use crate::kernel::entities::camel;
use crate::kernel::entities::sizes::body_of;
use crate::kernel::entities::{Entity, living_size};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Metadata, MetadataValue};

/// Whether an entity of this type is a mob that despawns unless it is persistent.
pub(crate) fn is_mob(kind: &str) -> bool {
    !matches!(kind, "armor_stand" | "mannequin") && living_size(kind).is_some()
}

/// [`is_mob`] of a kind, without a search by name.
pub(crate) fn is_mob_kind(kind: EntityKind) -> bool {
    let named = |name| !matches!(name, "armor_stand" | "mannequin");
    body_of(kind).is_some() && kind.info().is_some_and(|k| named(k.name))
}

impl State {
    /// Whether an entity is saved with its chunk.
    pub(crate) fn is_saved(&self, id: EntityId) -> bool {
        let Some(e) = self.entities.all.get(&id) else {
            return false;
        };
        let passing = |k: &str| matches!(k, "lightning_bolt" | "fishing_bobber");
        // A cloud that neither runs nor was stored would stay for ever.
        let idle = |k: &str| {
            k == "area_effect_cloud" && e.kept.is_none() && !self.projectiles.runs_cloud(id)
        };
        // As vanilla, a knot is never saved: its mobs keep the fence.
        !self.entities.knots.contains(&id)
            && !e.wounds.is_dying()
            && (e.owner.is_some()
                || e.kind
                    .info()
                    .is_some_and(|k| !passing(k.name) && !idle(k.name)))
    }

    /// An entity and its riders as a chunk holds them.
    pub(crate) fn record(&self, id: EntityId) -> Option<SavedEntity> {
        let e = self.entities.all.get(&id)?;
        let kind = e.kind.info()?.name;
        let mut kept = e.kept.as_deref().cloned().unwrap_or_default();
        self.write_gear(e, &mut kept.nbt);
        self.write_carried(kind, e, &mut kept.nbt);
        if living_size(kind).is_some() {
            exposure::write(&e.wounds.exposure, &mut kept.nbt);
        }
        let riders = e.riders.iter().filter(|&&r| self.is_saved(r));
        let mut passengers: Vec<SavedEntity> = riders.filter_map(|&r| self.record(r)).collect();
        passengers.extend(kept.passengers);
        Some(SavedEntity {
            kind: kind.to_owned(),
            uuid: e.uuid.into_bytes(),
            position: e.position.into(),
            motion: e.velocity.into(),
            rotation: e.rotation.into(),
            on_ground: e.on_ground,
            persistent: is_mob(kind) && e.natural.is_none(),
            leash: self.saved_leash(id, e.leash),
            life: e.life,
            tame: e.tame,
            health: e.wounds.health,
            effects: e.wounds.effects.iter().map(Into::into).collect(),
            absorption: e.wounds.absorption,
            loose: e.loose.as_ref().map(record_loose),
            shot: e.shot.as_ref().map(|s| Box::new(s.record(&e.metadata))),
            cloud: self.projectiles.saved_cloud(id).map(Box::new),
            state: Some(Box::new(self.record_state(id, e))),
            tags: self.entities.tags.saved(id),
            passengers,
            nbt: kept.nbt,
        })
    }

    fn record_state(&self, id: EntityId, e: &Entity) -> SavedState {
        // What a loose entity shows is what it holds, which is saved as that.
        let shown: Vec<&Metadata> = e
            .metadata
            .iter()
            .filter(|(index, _)| e.loose.is_none() || *index != CONTENT)
            .filter(|(index, _)| !camel::is_passing(e, *index))
            // A rocket is lit on a glider only until it is saved, as in vanilla. Whom a beam or
            // a tongue reaches is named by an ID of this run.
            .filter(|(_, value)| {
                use MetadataValue::{AttachedTo, Beam, Tongue};
                !matches!(value, AttachedTo(_) | Beam(_) | Tongue(_))
            })
            .collect();
        let synced = if shown.is_empty() {
            Vec::new()
        } else {
            serde_json::to_vec(&shown).unwrap_or_default()
        };
        SavedState {
            data: e.data,
            steered: e.steered,
            synced,
            natural: e.natural.map(|n| SavedNatural {
                size: [n.width, n.height],
                category: n.category,
                age: n.age,
                idle: n.idle,
            }),
            owner: e.owner.as_ref().map(|key| SavedOwner {
                plugin: key.plugin.clone(),
                number: key.number,
                components: self
                    .staged
                    .rows_of(&self.store, e.world(), id)
                    .into_iter()
                    .map(|(name, row)| {
                        let version = self.component_version(name).unwrap_or_default();
                        (name.to_owned(), version, row.to_vec())
                    })
                    .collect(),
                body: e.body.as_deref().cloned(),
            }),
            values: e.values.clone(),
            attributes: e.attributes,
            changed: e.saved_changes(),
        }
    }

    /// The schema version of a component that a plugin of this instance defines.
    pub(super) fn component_version(&self, name: &str) -> Option<u32> {
        let mut manifests = self.slots.iter().map(|s| &s.manifest);
        manifests.find_map(|m| m.components.get(name).map(|c| c.version))
    }

    pub(super) fn revive_loose(&self, loose: &SavedLoose) -> Option<Loose> {
        let content = if loose.item.is_empty() {
            Content::Orb(loose.value)
        } else {
            let items = self.worlds.item_data().ok()?;
            Content::Item(
                items
                    .format
                    .as_ref()?
                    .read_stack(&items.table, &loose.item)?,
            )
        };
        Some(Loose {
            content,
            age: loose.age,
            delay: loose.delay,
            owner: loose.owner.map(uuid::Uuid::from_bytes),
            health: crate::kernel::drops::HEALTH,
        })
    }
}

fn record_loose(loose: &Loose) -> SavedLoose {
    let (item, value) = match &loose.content {
        Content::Item(stack) => (stack.to_bytes(), 0),
        Content::Orb(value) => (Vec::new(), *value),
    };
    SavedLoose {
        item,
        value,
        age: loose.age,
        delay: loose.delay,
        owner: loose.owner.map(uuid::Uuid::into_bytes),
    }
}
