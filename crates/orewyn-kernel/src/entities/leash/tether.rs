//! The things that hang on a leash: mobs, and boats, which are no entities.

use crate::kernel::entities::Role;
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::boat;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::chunk_at;

/// One thing that can hang on a leash.
pub(super) struct Tether<'a> {
    pub(super) world: std::borrow::Cow<'a, str>,
    pub(super) position: [f64; 3],
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) holder: Option<EntityId>,
}

impl State {
    pub(super) fn tether(&self, id: EntityId) -> Option<Tether<'_>> {
        if let Some(e) = self.entities.all.get(&id) {
            let build = e.living.as_ref().map(|m| m.build);
            return Some(Tether {
                world: e.world().as_str().into(),
                position: e.position,
                width: build.map_or(0.0, |b| f64::from(b.width)),
                height: build.map_or(0.0, |b| f64::from(b.heights[0])),
                holder: e.leash,
            });
        }
        let (world, number) = self.tracking.boat_world(id)?;
        let boat = self.chunks.get(&world)?.boats.get(number)?;
        Some(Tether {
            position: boat.position,
            width: boat::WIDTH,
            height: boat::HEIGHT,
            holder: boat.leash,
            world: world.into(),
        })
    }

    /// Ties the thing to a holder, or lets it go.
    pub(super) fn set_leash(&mut self, id: EntityId, holder: Option<EntityId>) {
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.leash = holder;
            self.entities.leashes_changed.insert(id);
            return;
        }
        // Only the fence of a knot is saved.
        let fence: Option<Pos> = holder
            .filter(|h| self.entities.knots.contains(h))
            .and_then(|h| self.entities.all.get(&h))
            .map(|k| crate::kernel::drops::block_of(k.position));
        if let Some((world, number)) = self.tracking.boat_world(id)
            && let Some(chunks) = self.chunks.get_mut(&world)
            && let Some(boat) = chunks.boats.get_mut(number)
        {
            boat.leash = holder;
            boat.tied = fence;
            let at = chunk_at(boat.position);
            chunks.touch(at);
            self.entities.leashes_changed.insert(id);
        }
    }

    /// Everything that hangs on a leash, with its holder.
    pub(crate) fn leashed(&self) -> Vec<(EntityId, EntityId)> {
        let mobs = self.entities.all.peek(Role::Leashed).into_iter();
        let mobs = mobs.filter_map(|id| Some((id, self.entities.all.get(&id)?.leash?)));
        let boats = self.chunks.iter().flat_map(|(world, c)| {
            c.boats.iter().filter_map(move |(number, b)| {
                Some((self.tracking.boat_id(world, number)?, b.leash?))
            })
        });
        mobs.chain(boats).collect()
    }
}
