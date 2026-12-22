//! 1.20.5: the `scute` item is renamed to `turtle_scute`.

use loam_protocol::NbtCompound;

use crate::block_entities::rename;
use crate::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(3800, "turtle scute")
};

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    rename::item(c, &[("minecraft:scute", "minecraft:turtle_scute")])
}
