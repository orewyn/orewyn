//! 3108: only the overworld has blending data.

use crate::protocol::NbtCompound;

use super::blending;
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(3108, "remove blending data outside the overworld")
};

#[expect(clippy::unnecessary_wraps, reason = "a fixer hook")]
fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    if !blending::is_overworld(chunk) {
        chunk.remove("blending_data");
    }
    Ok(())
}
