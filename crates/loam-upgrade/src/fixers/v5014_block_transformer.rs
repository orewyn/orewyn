//! The inline `block_transformer` component goes.

use loam_protocol::NbtCompound;

use crate::fixer::{FixError, Fixer};
use crate::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(5014, "no block transformer component")
};

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        m.remove("minecraft:block_transformer");
        Ok(())
    })
}
