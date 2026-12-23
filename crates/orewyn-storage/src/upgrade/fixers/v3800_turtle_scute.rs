//! 1.20.5: the `scute` item is renamed to `turtle_scute`.

use orewyn_protocol::NbtCompound;

use crate::upgrade::block_entities::rename;
use crate::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(3800, "turtle scute")
};

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    rename::item(c, &[("minecraft:scute", "minecraft:turtle_scute")])
}
