//! The entity data that placed entities get while they are shown.

use std::sync::Arc;

use super::deliver::Outbox;
use super::scene::Scene;
use crate::kernel::entity_tracking::Tracker;
use crate::kernel::store::EntityId;
use crate::model::{EntityUpdate, Metadata, Tracked};

/// What changed since the last tick, and what this tick tells.
#[derive(Debug, Default)]
pub(super) struct Redescribed {
    queued: Vec<(EntityId, Vec<Metadata>)>,
    now: Vec<(EntityId, Vec<Metadata>)>,
}

impl Redescribed {
    pub(super) fn push(&mut self, id: EntityId, metadata: Vec<Metadata>) {
        self.queued.push((id, metadata));
    }

    pub(super) fn turn(&mut self) {
        self.now = std::mem::take(&mut self.queued);
    }

    pub(super) fn tell(&self, scene: &Scene, tracker: &Tracker, out: &mut Outbox) {
        for (id, metadata) in &self.now {
            if scene.sources.contains_key(id) {
                for &client in tracker.watchers(*id) {
                    let update = EntityUpdate {
                        id: id.0,
                        velocity: None,
                        movement: None,
                        head_yaw: None,
                        metadata: metadata.clone(),
                    };
                    out.then(client, Tracked::Update(Arc::new(update)));
                }
            }
        }
    }
}
