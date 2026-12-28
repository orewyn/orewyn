//! 5009: blending heights are floats; the largest double, "no value", stays the largest.

use crate::wire::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::list_at;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;
use crate::storage::upgrade::nbt_values::list;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(5009, "store blending heights as floats")
};

#[expect(
    clippy::cast_possible_truncation,
    reason = "vanilla narrows the heights to floats"
)]
fn narrow(height: &Nbt) -> Nbt {
    match height {
        Nbt::Double(v) if v.to_bits() == f64::MAX.to_bits() => Nbt::Float(f32::MAX),
        Nbt::Double(v) => Nbt::Float(*v as f32),
        other => other.clone(),
    }
}

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    child(chunk, "blending_data", |b| {
        let Some(heights) = list_at(b, "heights") else {
            return Ok(());
        };
        let heights = heights.iter().map(narrow).collect();
        b.insert("heights", list("heights", heights)?);
        Ok(())
    })
}
