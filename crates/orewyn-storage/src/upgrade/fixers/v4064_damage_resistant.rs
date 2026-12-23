//! 1.21.2: `minecraft:fire_resistant` becomes `minecraft:damage_resistant`.

use orewyn_protocol::NbtCompound;

use crate::upgrade::block_entities::util::{compound, text_tag};
use crate::upgrade::fixer::{FixError, Fixer};
use crate::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(4064, "damage resistant component")
};

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        if m.remove("minecraft:fire_resistant").is_some() {
            let types = compound([("types", text_tag("#minecraft:is_fire"))]);
            m.insert("minecraft:damage_resistant", types);
        }
        Ok(())
    })
}
