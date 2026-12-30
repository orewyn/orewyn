//! Gives a new entity the fields that its chunk held.

use orewyn_shared::world::SavedEntity;

use super::exposure;
use super::record::is_mob;
use crate::kernel::drops::{CONTENT, Content, Loose};
use crate::kernel::entities::{Entity, Natural, living_size};
use crate::model::{EffectInstance, MetadataValue};

/// Gives a new entity what was stored.
pub(super) fn restore(entity: &mut Entity, saved: &SavedEntity, loose: Option<Loose>) {
    entity.velocity = saved.motion.into();
    entity.rotation = saved.rotation.into();
    entity.on_ground = saved.on_ground;
    entity.keep(saved.nbt.clone());
    if let Some(state) = &saved.state {
        entity.data = state.data;
        entity.values.clone_from(&state.values);
        entity.steered = state.steered;
        entity.metadata = serde_json::from_slice(&state.synced).unwrap_or_default();
        entity.attributes = state.attributes;
        entity.load_changes(&state.changed);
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
    if living_size(&saved.kind).is_some() {
        exposure::read(&saved.nbt, &mut entity.wounds.exposure);
    }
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
