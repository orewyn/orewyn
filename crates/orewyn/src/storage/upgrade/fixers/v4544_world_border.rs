//! 4544: the world border is one compound.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt_values::{double_or, int, int_or};
use crate::storage::upgrade::walk;

const DOUBLES: [(&str, &str, f64); 6] = [
    ("BorderCenterX", "center_x", 0.0),
    ("BorderCenterZ", "center_z", 0.0),
    ("BorderSize", "size", 5.999_996_8e7),
    ("BorderSizeLerpTarget", "lerp_target", 0.0),
    ("BorderSafeZone", "safe_zone", 5.0),
    ("BorderDamagePerBlock", "damage_per_block", 0.2),
];
const INTS: [(&str, &str, i32); 2] = [
    ("BorderWarningBlocks", "warning_blocks", 5),
    ("BorderWarningTime", "warning_time", 15),
];

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, level)),
    ..Fixer::new(4544, "gather the world border")
};

#[expect(clippy::unnecessary_wraps, reason = "a walker callback")]
fn level(level: &mut NbtCompound) -> Result<(), FixError> {
    let mut border = NbtCompound::new();
    for (old, new, default) in DOUBLES {
        border.insert(new, Nbt::Double(double_or(level, old, default)));
        level.remove(old);
    }
    let lerp = int(level, "BorderSizeLerpTime").unwrap_or(0);
    border.insert("lerp_time", Nbt::Long(lerp));
    level.remove("BorderSizeLerpTime");
    for (old, new, default) in INTS {
        border.insert(new, Nbt::Int(int_or(level, old, default)));
        level.remove(old);
    }
    level.insert("world_border", Nbt::Compound(border));
    Ok(())
}
