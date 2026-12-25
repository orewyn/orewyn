//! How the vanilla blocks of a structure are turned and which of them a load keeps.

mod jigsaw;
pub(crate) mod plot;

use orewyn_shared::world::behaviour::{
    BlockView, JigsawBuild, JigsawStart, Stamps, StructureMirror, StructureRotation,
};

use super::VanillaBlocks;
use crate::vanilla::worldgen::random::JavaRandom;
use crate::vanilla::worldgen::structure::{Mirror, Rotation};

impl Stamps for VanillaBlocks {
    fn turned(&self, state: u32, mirror: StructureMirror, rotation: StructureRotation) -> u32 {
        // Both lists are in vanilla's order.
        let states = &self.data.states;
        let flips = [Mirror::None, Mirror::LeftRight, Mirror::FrontBack];
        let mirrored = states.mirror(state, flips[mirror as usize]);
        states.rotate(mirrored, Rotation::ALL[rotation as usize])
    }

    fn kept(&self, count: usize, integrity: f32, seed: i64) -> Vec<bool> {
        let mut random = JavaRandom::new(seed);
        (0..count)
            .map(|_| random.next_float() <= integrity)
            .collect()
    }

    fn jigsaw(&self, view: &dyn BlockView, start: &JigsawStart<'_>) -> Option<JigsawBuild> {
        let world = self.world(view);
        jigsaw::generate(world, &self.trees.0, &self.data_dir, start)
    }
}
