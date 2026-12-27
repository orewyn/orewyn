//! The points of interest that mobs hold: a ticket of the chunk, and the memory of the mob
//! that says which ([ADR-0721](../../../../../docs/adr/ADR-0721-plugins-claim-points-of-interest.md)).

use orewyn_shared::world::poi::PoiType;
use uuid::Uuid;

use super::saving::record::is_mob;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::memories::{KEYS, Place, recall, remember};

/// The memory that holds a claimed point of `kind`; `None` for one that takes no claim.
pub fn key_of(kind: &PoiType) -> Option<&'static str> {
    match kind.name {
        "home" => Some("minecraft:home"),
        "meeting" => Some("minecraft:meeting_point"),
        _ => (kind.max_tickets > 0).then_some("minecraft:job_site"),
    }
}

impl State {
    /// Takes a ticket of the point at `pos` for a mob of the world. It gives back the one that
    /// the mob held for the same memory. `false` if there is no such mob or no free ticket.
    pub(crate) fn claim_point(&mut self, world: &str, mob: Uuid, pos: [i32; 3]) -> bool {
        self.settle_points(world);
        let Some(id) = self.claimer(world, mob) else {
            return false;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return false;
        };
        let Some(key) = chunks.point_kind(pos).and_then(key_of) else {
            return false;
        };
        let place = Place {
            dimension: world.to_owned(),
            pos,
        };
        let held = self.recalled(id, key);
        if held.as_ref() == Some(&place) {
            return true;
        }
        let claimed = self
            .chunks
            .get_mut(world)
            .is_some_and(|c| c.claim_point(pos));
        if claimed {
            self.write_memory(id, key, Some(&place));
            if let Some(old) = held {
                self.give_ticket_back(&old);
            }
        }
        claimed
    }

    /// Gives back the ticket that a mob of the world holds at `pos`, if it holds one.
    pub(crate) fn release_point_of(&mut self, world: &str, mob: Uuid, pos: [i32; 3]) {
        self.settle_points(world);
        let Some(id) = self.claimer(world, mob) else {
            return;
        };
        let held = |key: &&str| {
            self.recalled(id, key)
                .is_some_and(|p| p.dimension == world && p.pos == pos)
        };
        if let Some(key) = KEYS.into_iter().find(held) {
            self.forget_point(id, key);
        }
    }

    /// Gives back every ticket of an entity, which is about to be gone for good.
    pub(crate) fn free_points(&mut self, id: EntityId) {
        for key in KEYS {
            self.forget_point(id, key);
        }
    }

    /// Makes the mobs forget the points whose block went, with their claims, and gives back
    /// what waited for its chunk.
    pub(crate) fn settle_points(&mut self, world: &str) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.pay_points_owed();
        let lost = chunks.take_lost_points();
        if lost.is_empty() {
            return;
        }
        // `ponytail:` every entity is looked at; a mob that is not loaded keeps its memory, as
        // in vanilla. Upgrade path: an index of the holders by point.
        self.forget_memories(|p| p.dimension == world && lost.contains(&p.pos));
    }

    /// Makes every mob forget its points of a world, without giving a ticket back: a reset of
    /// the world has taken the claims.
    pub(crate) fn forget_points_of(&mut self, world: &str) {
        self.forget_memories(|p| p.dimension == world);
    }

    /// Makes the mobs that a copy took up from its template hold their points in the copy,
    /// not in the world that the template was saved from.
    pub(crate) fn move_points_into_copy(&mut self, world: &str) {
        if !self.chunks.get(world).is_some_and(WorldChunks::is_copy) {
            return;
        }
        let ids: Vec<EntityId> = self.entities.all.of(world).map(|(&id, _)| id).collect();
        for id in ids {
            for key in KEYS {
                if let Some(mut place) = self.recalled(id, key)
                    && place.dimension != world
                {
                    world.clone_into(&mut place.dimension);
                    self.write_memory(id, key, Some(&place));
                }
            }
        }
    }

    fn forget_memories(&mut self, gone: impl Fn(&Place) -> bool) {
        let ids: Vec<EntityId> = self.entities.all.iter().map(|(&id, _)| id).collect();
        for id in ids {
            for key in KEYS {
                if self.recalled(id, key).is_some_and(|p| gone(&p)) {
                    self.write_memory(id, key, None);
                }
            }
        }
    }

    fn claimer(&mut self, world: &str, mob: Uuid) -> Option<EntityId> {
        let (id, e) = self.entities.named(mob)?;
        let lives = e.world() == world && !e.wounds.is_dying();
        let mob = e.kind.info().is_some_and(|k| is_mob(k.name));
        (lives && mob).then_some(id)
    }

    fn recalled(&self, id: EntityId, key: &str) -> Option<Place> {
        recall(&self.entities.all.get(&id)?.kept.as_deref()?.nbt, key)
    }

    fn write_memory(&mut self, id: EntityId, key: &str, place: Option<&Place>) {
        if let Some(e) = self.entities.all.get_mut(&id) {
            let kept = e.kept.get_or_insert_with(Box::default);
            kept.nbt = remember(&kept.nbt, key, place);
        }
    }

    fn forget_point(&mut self, id: EntityId, key: &str) {
        if let Some(place) = self.recalled(id, key) {
            self.write_memory(id, key, None);
            self.give_ticket_back(&place);
        }
    }

    fn give_ticket_back(&mut self, place: &Place) {
        if let Some(chunks) = self.chunks.get_mut(&place.dimension) {
            chunks.give_point_back(place.pos);
        }
    }
}
