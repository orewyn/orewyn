//! 4290: the names of custom boss events in `level.dat` are NBT, not JSON strings.

use loam_protocol::NbtCompound;

use crate::block_entities::text;
use crate::fixer::{FixError, Fixer};
use crate::nbt_values::values;
use crate::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, level)),
    ..Fixer::new(4290, "unflatten the boss event names")
};

fn level(level: &mut NbtCompound) -> Result<(), FixError> {
    values(level, "CustomBossEvents", |event| {
        if let Some(name) = event.get_mut("Name") {
            text::unflatten(name);
        }
        Ok(())
    })
}
