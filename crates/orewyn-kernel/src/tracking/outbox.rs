//! What one tick tells each client.

use std::collections::BTreeMap;

use crate::model::Tracked;

use super::scene::Scene;
use crate::kernel::entity_tracking::Tracker;
use crate::kernel::store::EntityId;

/// What each client is told this tick. What leaves view goes first: an entity that a client
/// loses in one world may appear to it again in the same tick.
#[derive(Default)]
pub(super) struct Outbox {
    first: BTreeMap<EntityId, Vec<Tracked>>,
    then: BTreeMap<EntityId, Vec<Tracked>>,
}

impl Outbox {
    pub(super) fn first(&mut self, client: EntityId) -> &mut Vec<Tracked> {
        self.first.entry(client).or_default()
    }

    pub(super) fn then(&mut self, client: EntityId, what: Tracked) {
        self.then.entry(client).or_default().push(what);
    }

    /// Tells each viewer of `id` what `what` makes, if `id` is in `scene`.
    pub(super) fn watched(
        &mut self,
        scene: &Scene,
        tracker: &Tracker,
        id: EntityId,
        what: impl Fn() -> Tracked,
    ) {
        if scene.sources.contains_key(&id) {
            for &client in tracker.watchers(id) {
                self.then(client, what());
            }
        }
    }

    pub(super) fn into_commands(mut self) -> BTreeMap<EntityId, Vec<Tracked>> {
        for (client, more) in self.then {
            self.first.entry(client).or_default().extend(more);
        }
        self.first.retain(|_, c| !c.is_empty());
        self.first
    }
}
