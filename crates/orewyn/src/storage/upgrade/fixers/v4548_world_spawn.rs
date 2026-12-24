//! 4548: the world spawn is one compound.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt_values::int_or;
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, level)),
    ..Fixer::new(4548, "gather the world spawn")
};

#[expect(
    clippy::cast_possible_truncation,
    reason = "vanilla reads the angle as a float"
)]
#[expect(clippy::unnecessary_wraps, reason = "a walker callback")]
fn level(level: &mut NbtCompound) -> Result<(), FixError> {
    let pos = ["SpawnX", "SpawnY", "SpawnZ"]
        .map(|k| int_or(level, k, 0))
        .to_vec();
    let yaw = match level.get("SpawnAngle") {
        Some(Nbt::Float(v)) => *v,
        Some(Nbt::Double(v)) => *v as f32,
        _ => 0.0,
    };
    for key in ["SpawnX", "SpawnY", "SpawnZ", "SpawnAngle"] {
        level.remove(key);
    }
    let spawn = NbtCompound::new()
        .with("dimension", Nbt::String("minecraft:overworld".to_owned()))
        .with("pos", Nbt::IntArray(pos))
        .with("yaw", Nbt::Float(yaw))
        .with("pitch", Nbt::Float(0.0));
    level.insert("spawn", Nbt::Compound(spawn));
    Ok(())
}
