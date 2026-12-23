//! The inline `block_transformer` component goes.

use orewyn_protocol::NbtCompound;

use crate::upgrade::fixer::{FixError, Fixer};
use crate::upgrade::nbt::child;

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
