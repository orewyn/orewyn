//! What plugins read of the area effect clouds, and the radius that they set
//! ([ADR-3618](../../../../docs/adr/ADR-3618-plugins-shrink-effect-clouds.md)).

use std::collections::BTreeMap;

use uuid::Uuid;

use super::cloud::{Cloud, LEAST_RADIUS, RADIUS};
use crate::kernel::tick::State;
use crate::kernel::worlds::SeenCloud;
use crate::model::MetadataValue;

impl State {
    pub(crate) fn publish_clouds(&self) {
        if !self.worlds.wants::<SeenCloud>() {
            return;
        }
        let mut worlds: BTreeMap<String, Vec<SeenCloud>> = BTreeMap::new();
        for (id, cloud) in &self.projectiles.clouds {
            let Some(entity) = self.entities.all.get(id) else {
                continue;
            };
            let seen = SeenCloud {
                uuid: entity.uuid,
                position: entity.position,
                radius: cloud.radius,
                ticks_left: ticks_left(cloud),
                dragon_breath: cloud.breath,
            };
            let world = entity.world().clone();
            worlds.entry(world).or_default().push(seen);
        }
        self.worlds.publish(worlds);
    }

    /// Sets the radius of the cloud `uuid` of `world`, and takes it away when that is less
    /// than a cloud has. Nothing happens when there is no such cloud.
    pub(crate) fn set_cloud_radius(&mut self, world: &str, uuid: Uuid, radius: f32) {
        let named = self.projectiles.clouds.keys().copied().find(|id| {
            let entity = self.entities.all.get(id);
            entity.is_some_and(|e| e.uuid == uuid && e.world() == world)
        });
        let Some(id) = named else {
            return;
        };
        if radius < LEAST_RADIUS {
            self.projectiles.clouds.remove(&id);
            self.remove_entity(id);
            return;
        }
        if let Some(cloud) = self.projectiles.clouds.get_mut(&id) {
            cloud.radius = radius;
        }
        if let Some(entity) = self.entities.all.get_mut(&id) {
            entity.describe(vec![(RADIUS, MetadataValue::Float(radius))]);
        }
    }
}

/// The ticks until `cloud` ends by age.
fn ticks_left(cloud: &Cloud) -> Option<u32> {
    let lasts = u32::try_from(cloud.duration).ok()?;
    Some(cloud.wait.saturating_add(lasts).saturating_sub(cloud.age))
}
