//! What `summon` puts into a world, for the command and for plugins.

use orewyn_shared::world::spawning::Looks;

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
        if kind == "skeleton_horse" && data.as_ref().is_some_and(|d| d.trap) {
            self.set_trap(world, at);
            return true;
        }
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

    /// Gives the summoned mob `id` what its data says.
    fn summoned_with(&mut self, id: EntityId, kind: &str, data: SummonData) {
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
