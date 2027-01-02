//! Every entity that a selector can find, with what it reads of each.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::entities::{Entity, target_size};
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
    /// Its hitbox, as a hit reads it.
    pub bounds: Aabb,
}

/// The hitbox of an entity of the store; a point for one that nothing can point at.
fn hitbox(e: &Entity) -> Aabb {
    let size = e.kind.info().and_then(|k| target_size(k.name, e));
    let (width, height) = size.unwrap_or_default();
    e.opened(Aabb::of_entity(e.position.into(), width, height))
}

impl State {
    /// Every player in the order in which they joined, then every other entity, chunked or
    /// not.
    pub(super) fn seen(&self) -> Vec<Seen> {
        let player = EntityKind::by_name("player");
        let mut players: Vec<EntityId> = self.players.values().copied().collect();
        players.sort_unstable();
        let players = players.into_iter().filter_map(|id| {
            let (p, bounds, _) = self.box_of(id)?;
            Some(Seen {
                id,
                kind: player?,
                world: self.members.get(&id)?.clone(),
                position: p.block(),
                rotation: [p.yaw, p.pitch],
                bounds,
            })
        });
        // `ponytail:` the NPCs of plugins are not in the entity list, so no selector finds
        // them. Upgrade path: one list of every entity.
        let others = self.entities.all.iter().map(|(&id, e)| Seen {
            id,
            kind: e.kind,
            world: e.world().clone(),
            position: e.position,
            rotation: e.rotation,
            bounds: hitbox(e),
        });
        let chunked = self.all_chunked().into_iter().filter_map(|(id, c)| {
            Some(Seen {
                id,
                kind: EntityKind::by_name(c.kind)?,
                world: c.world,
                position: c.position,
                rotation: c.rotation,
                bounds: Aabb::of_entity(c.position.into(), c.size[0], c.size[1]),
            })
        });
        // Selectors keep the order of the IDs, over all worlds.
        let mut others: Vec<Seen> = others.chain(chunked).collect();
        others.sort_unstable_by_key(|seen| seen.id);
        players.chain(others).collect()
    }
}
