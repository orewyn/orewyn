//! What `summon` puts into a world, for the command and for plugins.

use orewyn_shared::world::spawning::{Looks, NewMob};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::living_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::SummonData;

impl State {
    /// Puts a mob of `kind` at `at`, with what `data` says; `false` if no mob of that kind
    /// can be made there.
    pub(crate) fn summon_mob(
        &mut self,
        world: &str,
        kind: &str,
        at: [f64; 3],
        yaw: f32,
        data: Option<SummonData>,
    ) -> bool {
        // As vanilla, one summoned with data gets none of the random looks of a new mob.
        let looks = data.as_ref().map(|_| Looks::default());
        let Some(id) = self.add_made(world, kind, at, yaw, looks) else {
            return false;
        };
        // As vanilla, one without data is a new mob, which its type outfits.
        match data {
            Some(data) => self.summoned_with(id, kind, data),
            None => self.outfit(id),
        }
        true
    }

    /// Adds a mob that the spawn cycle neither counts nor removes.
    pub(crate) fn add_lasting(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
    ) -> Option<EntityId> {
        self.add_made(world, kind, position, yaw, None)
    }

    /// [`Self::add_lasting`] with `looks`, instead of those of a new mob.
    pub(crate) fn add_made(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
        looks: Option<Looks>,
    ) -> Option<EntityId> {
        let (width, height, _) = living_size(kind)?;
        let mob = NewMob {
            kind: kind.to_owned(),
            position: position.into(),
            yaw,
            width: width.into(),
            height: height.into(),
            rule: None,
            looks,
        };
        let seed = self.chunks.get(world).map_or(0, WorldChunks::seed);
        let id = self.add_natural(world, seed.cast_unsigned(), &mob, None)?;
        self.entities.all.get_mut(&id)?.natural = None;
        Some(id)
    }

    /// Gives the summoned mob `id` what its data says.
    fn summoned_with(&mut self, id: EntityId, kind: &str, data: SummonData) {
        // As vanilla, data that says no size gives the smallest.
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.size_sulfur_cube(1);
        }
        // Both horns first, so that the data may say otherwise.
        if kind == "goat" {
            self.horn_goat(id);
        }
        if kind == "zombie" {
            self.set_zombie(id, data.baby, data.breaks_doors);
        }
        if let Some(age) = data.age {
            self.set_young(id, age);
        }
        self.wear(id, kind, data.nbt);
        // After its looks, which the flags of a tamed one add to.
        self.set_bond(id, data.tame, data.love);
    }
}
