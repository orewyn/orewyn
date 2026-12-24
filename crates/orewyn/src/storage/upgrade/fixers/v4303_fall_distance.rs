//! 4303: `FallDistance` is now the double `fall_distance`.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt_values::double_or;

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4303, "fall distance")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if c.get("FallDistance").is_some() {
        let distance = double_or(c, "FallDistance", 0.0);
        c.remove("FallDistance");
        c.insert("fall_distance", Nbt::Double(distance));
    }
    Ok(())
}
