//! 3077: drops the light of a chunk whose light is not on; vanilla ignored it.

use loam_protocol::NbtCompound;

use super::light;
use crate::fixer::{FixError, Fixer};
use crate::nbt_values::flag;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(3077, "delete ignored light data")
};

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    if flag(chunk, "isLightOn") {
        return Ok(());
    }
    light::remove_arrays(chunk)
}
