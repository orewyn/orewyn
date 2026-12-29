//! What is saved of an area effect cloud, and the shot or cloud that is made again
//! ([ADR-2866](../../../../docs/adr/ADR-2866-clouds-and-rockets-are-saved.md)).

use std::collections::BTreeMap;

use orewyn_shared::world::{SavedCloud, SavedEffect, SavedEntity, SavedRocket};
use uuid::Uuid;

use super::cloud::{Cloud, OPAQUE, PARTICLE, RADIUS, WAITING};
use super::rocket::Rocket;
use super::{Projectiles, Shot};
use crate::kernel::combat::Potion;
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ItemStack, PotionContents};
use crate::model::{EffectInstance, Metadata, MetadataValue};

impl Projectiles {
    /// Whether the entity is a cloud that runs.
    pub(crate) fn runs_cloud(&self, id: EntityId) -> bool {
        self.clouds.contains_key(&id)
    }

    /// What a chunk holds of a cloud that runs. Whom it has affected is not kept, as in
    /// vanilla.
    pub(crate) fn saved_cloud(&self, id: EntityId) -> Option<SavedCloud> {
        let cloud = self.clouds.get(&id)?;
        Some(SavedCloud {
            owner: cloud.thrower.map(Uuid::into_bytes),
            age: cloud.age,
            wait: cloud.wait,
            duration: cloud.duration,
            again: cloud.again,
            radius: cloud.radius,
            radius_per_tick: cloud.radius_per_tick,
            radius_on_use: cloud.radius_on_use,
            potion: None,
            effects: cloud.effects.iter().map(SavedEffect::from).collect(),
            color: Some(cloud.color & !OPAQUE),
            scale: 1.0,
        })
    }
}

/// The flying part of a stored entity, with what clients are told of it.
#[derive(Debug)]
pub(crate) struct Airborne {
    shot: Option<(Box<Shot>, Vec<Metadata>)>,
    cloud: Option<(Cloud, Vec<Metadata>)>,
}

impl State {
    /// The rocket part of a saved shot, whose stars its stack states. A glider that it was
    /// lit on is not kept.
    pub(super) fn revive_rocket(&self, saved: SavedRocket, item: Option<&ItemStack>) -> Rocket {
        let format = self.inventories.data.format.as_ref();
        let stars = format
            .zip(item)
            .map_or(0, |(f, i)| f.fireworks(&i.components).1);
        Rocket {
            life: saved.life,
            lifetime: saved.lifetime,
            stars,
            attached: false,
        }
    }

    /// The shot or cloud that `saved` was.
    ///
    /// # Errors
    ///
    /// The stack of a shot cannot be read.
    pub(crate) fn revive_airborne(&self, saved: &SavedEntity) -> Result<Airborne, ()> {
        let shot = match &saved.shot {
            Some(_) => Some(self.revive_shot(saved).ok_or(())?),
            None => None,
        };
        let cloud = saved.cloud.as_deref().map(revive_cloud);
        Ok(Airborne { shot, cloud })
    }

    /// Gives a new entity its flying part. `foreign` says that another program wrote it, so
    /// that it does not show itself yet.
    pub(crate) fn take_flight(
        &mut self,
        id: EntityId,
        entity: &mut Entity,
        airborne: Airborne,
        foreign: bool,
    ) {
        if let Some((shot, told)) = airborne.shot {
            entity.metadata.extend(told);
            entity.velocity = shot.velocity();
            entity.shot = Some(shot);
        }
        if let Some((cloud, told)) = airborne.cloud {
            if foreign {
                entity.metadata.extend(told);
            }
            self.projectiles.clouds.insert(id, cloud);
        }
    }
}

/// The cloud that `saved` was, and what clients are told of one that another program
/// wrote.
fn revive_cloud(saved: &SavedCloud) -> (Cloud, Vec<Metadata>) {
    let effects = saved.effects.iter().filter_map(EffectInstance::of_saved);
    let contents = PotionContents {
        potion: saved.potion.clone(),
        custom_effects: effects.collect(),
        custom_color: saved.color,
        duration_scale: Some(saved.scale),
    };
    let potion = Potion::of(contents, 1.0);
    let thrower = saved.owner.map(Uuid::from_bytes);
    let cloud = Cloud {
        owner: None,
        thrower,
        effects: potion.scaled_effects(),
        color: potion.color,
        age: saved.age,
        wait: saved.wait,
        duration: saved.duration,
        again: saved.again,
        radius: saved.radius,
        radius_per_tick: saved.radius_per_tick,
        radius_on_use: saved.radius_on_use,
        victims: BTreeMap::new(),
    };
    let told = vec![
        (RADIUS, MetadataValue::Float(cloud.radius)),
        (WAITING, MetadataValue::Bool(cloud.age < cloud.wait)),
        (PARTICLE, MetadataValue::Tint(cloud.color | OPAQUE)),
    ];
    (cloud, told)
}
