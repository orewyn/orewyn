//! The mobs of each kind, as the others of a kind see them.

use std::collections::BTreeMap;

use orewyn_shared::world::mobs::MobPeer;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// The mobs of `ids` by kind, as the others of a kind see them.
    pub(super) fn peers_of(&self, ids: &[EntityId]) -> BTreeMap<&'static str, Vec<MobPeer>> {
        let mut peers: BTreeMap<&str, Vec<MobPeer>> = BTreeMap::new();
        for e in ids.iter().filter_map(|id| self.entities.all.get(id)) {
            if let Some(kind) = e.kind.info() {
                peers.entry(kind.name).or_default().push(MobPeer {
                    id: e.uuid.as_u128(),
                    feet: e.position.into(),
                    baby: e.life.is_baby(),
                    in_love: e.life.love > 0,
                });
            }
        }
        peers
    }
}
