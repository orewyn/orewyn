//! 4187: the follow range of some mobs gets its right base value.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{ensure_namespaced, is_id, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::each;
use crate::storage::upgrade::nbt_values::double_or;

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4187, "follow range")
};

/// The mob, the wrong base value and the right one.
const RANGES: &[(&str, f64, f64)] = &[
    ("minecraft:villager", 48.0, 16.0),
    ("minecraft:bee", 48.0, 16.0),
    ("minecraft:allay", 48.0, 16.0),
    ("minecraft:llama", 40.0, 16.0),
    ("minecraft:piglin_brute", 16.0, 12.0),
    ("minecraft:warden", 16.0, 24.0),
];

fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    let Some(&(_, wrong, right)) = RANGES.iter().find(|(id, ..)| is_id(c, id)) else {
        return Ok(());
    };
    each(c, "attributes", |a| {
        let id = str_at(a, "id").map(ensure_namespaced);
        if id.as_deref() == Some("minecraft:follow_range") {
            let base = double_or(a, "base", 0.0);
            #[expect(clippy::float_cmp, reason = "vanilla compares exactly")]
            let new = if base == wrong { right } else { base };
            a.insert("base", Nbt::Double(new));
        }
        Ok(())
    })
}
