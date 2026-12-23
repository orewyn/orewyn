//! 5138: drops the four heightmaps of a finished chunk; vanilla computes them again on load.

use orewyn_protocol::NbtCompound;

use crate::upgrade::fixer::{FixError, Fixer};
use crate::upgrade::nbt::child;

const MAPS: [&str; 4] = [
    "WORLD_SURFACE",
    "OCEAN_FLOOR",
    "MOTION_BLOCKING",
    "MOTION_BLOCKING_NO_LEAVES",
];

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(5138, "clear the heightmaps")
};

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    child(chunk, "Heightmaps", |maps| {
        for name in MAPS {
            maps.remove(name);
        }
        Ok(())
    })
}
