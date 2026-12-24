//! The structure search of a world: [`crate::vanilla::worldgen::structure::WorldStructures::nearest`]
//! with this thread's generator.

use orewyn_shared::world::provider::WorldCtx;

use super::VanillaGenerator;

impl VanillaGenerator {
    pub(super) fn locate(
        &self,
        world: &WorldCtx,
        structure: &str,
        from: [i32; 3],
        radius: i32,
    ) -> Result<Option<[i32; 3]>, String> {
        if self.catalog()?.structure(structure).is_none() {
            return Err(format!("no structure `{structure}`"));
        }
        if !world.structures {
            return Ok(None);
        }
        self.with_local(world.seed, world.structures, |local| {
            // A world with structures has them in every worker's state.
            let structures = local.structures.as_ref().ok_or("no structures")?;
            structures
                .nearest(local.world.borrow().terrain(), structure, from, radius)
                .map_err(|e| format!("{}: {e}", self.stem.id))
        })?
    }
}
