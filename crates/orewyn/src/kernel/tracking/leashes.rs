//! Who holds which leash, told to those who see the mob: when it changes, and when the mob or
//! its knot comes into view.

use std::collections::{BTreeMap, BTreeSet};

use super::deliver::Outbox;
use super::scene::Scene;
use crate::kernel::entity_tracking::{Report, Tracker};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{LeashHolder, Tracked};

/// Which entities came into view of which clients.
pub(super) fn appeared(report: &Report) -> BTreeSet<(EntityId, EntityId)> {
    report
        .entries()
        .iter()
        .filter(|e| e.spawn.is_some())
        .flat_map(|e| report.appeared(e).iter().map(|&client| (e.entity, client)))
        .collect()
}

impl State {
    pub(super) fn tell_leashes(
        &self,
        scene: &Scene,
        tracker: &Tracker,
        appeared: &BTreeSet<(EntityId, EntityId)>,
        out: &mut Outbox,
    ) {
        let mut tied: BTreeMap<EntityId, Option<EntityId>> = self
            .entities
            .leashes_changed
            .iter()
            .map(|&id| (id, None))
            .collect();
        tied.extend(self.leashed().into_iter().map(|(id, h)| (id, Some(h))));
        for (id, leash) in tied {
            let changed = self.entities.leashes_changed.contains(&id);
            if !scene.sources.contains_key(&id) {
                continue;
            }
            let holder = leash.and_then(|h| self.leash_holder(h));
            for &client in tracker.watchers(id) {
                let knot_appeared = leash.is_some_and(|h| appeared.contains(&(h, client)));
                if changed || knot_appeared || appeared.contains(&(id, client)) {
                    out.then(client, Tracked::Leash { id: id.0, holder });
                }
            }
        }
    }

    fn leash_holder(&self, holder: EntityId) -> Option<LeashHolder> {
        if self.entities.knots.contains(&holder) {
            return Some(LeashHolder::Knot(holder.0));
        }
        let mut players = self.players.iter();
        let found = players.find(|&(_, &entity)| entity == holder);
        found.map(|(&uuid, _)| LeashHolder::Player(uuid))
    }
}
