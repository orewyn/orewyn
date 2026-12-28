//! 1.20.5: the `scute` item is renamed to `turtle_scute`.

use crate::storage::upgrade::block_entities::rename;
use crate::storage::upgrade::fixer::Fixer;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(|c| rename::item(c, &[("minecraft:scute", "minecraft:turtle_scute")])),
    ..Fixer::new(3800, "turtle scute")
};
