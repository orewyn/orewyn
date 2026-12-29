//! Every entity that a selector can find, with what it reads of each.

use super::select::size;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What a selector reads of one entity.
pub(super) struct Seen {
    pub id: EntityId,
    pub kind: EntityKind,
    pub world: String,
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// The width and height of its box.
    pub size: [f64; 2],
}

impl State {
    /// Every player in the order in which they joined, then every other entity, chunked or
    /// not.
    pub(super) fn seen(&self) -> Vec<Seen> {
        let player = EntityKind::by_name("player");
        let mut players: Vec<EntityId> = self.players.values().copied().collect();
        players.sort_unstable();
        let players = players.into_iter().filter_map(|id| {
            let p = self.activity.positions.get(&id)?;
            Some(Seen {
                id,
                kind: player?,
                world: self.members.get(&id)?.clone(),
                position: p.block(),
                rotation: [p.yaw, p.pitch],
                size: size(player?),
            })
        });
        // `ponytail:` falling blocks and the NPCs of plugins are not in the entity list, so
        // no selector finds them. Upgrade path: one list of every entity.
        let others = self.entities.all.iter().map(|(&id, e)| Seen {
            id,
            kind: e.kind,
            world: e.world().clone(),
            position: e.position,
            rotation: e.rotation,
            size: size(e.kind),
        });
        let chunked = self.all_chunked().into_iter().filter_map(|(id, c)| {
            Some(Seen {
                id,
                kind: EntityKind::by_name(c.kind)?,
                world: c.world,
                position: c.position,
                rotation: c.rotation,
                size: c.size,
            })
        });
        // Selectors keep the order of the IDs, over all worlds.
        let mut others: Vec<Seen> = others.chain(chunked).collect();
        others.sort_unstable_by_key(|seen| seen.id);
        players.chain(others).collect()
    }
}
