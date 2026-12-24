//! 1.21.4: equippable assets and custom model data.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound, list, number, rename_key};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(4175, "equippable and custom model data components")
};

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        #[expect(clippy::cast_precision_loss, reason = "vanilla casts to a float")]
        if let Some(value) = m.get("minecraft:custom_model_data").and_then(number) {
            let floats = list(vec![Nbt::Float(value as f32)]);
            m.insert(
                "minecraft:custom_model_data",
                compound([("floats", floats)]),
            );
        }
        child(m, "minecraft:equippable", |e| {
            rename_key(e, "model", "asset_id");
            Ok(())
        })
    })
}
