//! What the blending steps share.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::nbt_values::int;

/// Whether a chunk is of the overworld. A chunk does not name its dimension, so this
/// goes by its lowest chunk section, which is -4 only there.
// ponytail: a custom dimension that starts at y=-64 counts as the overworld; give the
// upgrade contract the dimension when such a world matters.
pub(super) fn is_overworld(chunk: &NbtCompound) -> bool {
    int(chunk, "yPos") == Some(-4)
}
