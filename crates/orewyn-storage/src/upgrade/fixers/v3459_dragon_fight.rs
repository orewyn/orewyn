//! 3459: the dragon fight is at the top of `level.dat`, and its portal is an int array.

use crate::wire::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::compound_at;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt_values::int_or;
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, level)),
    ..Fixer::new(3459, "move the dragon fight")
};

#[expect(clippy::unnecessary_wraps, reason = "a walker callback")]
fn level(level: &mut NbtCompound) -> Result<(), FixError> {
    if level.get("DragonFight").is_some() {
        return Ok(());
    }
    let mut fight = compound_at(level, "DimensionData")
        .and_then(|dimensions| compound_at(dimensions, "1"))
        .and_then(|end| compound_at(end, "DragonFight"))
        .cloned()
        .unwrap_or_default();
    if let Some(Nbt::Compound(p)) = fight.get("ExitPortalLocation") {
        let pos = ["X", "Y", "Z"].map(|k| int_or(p, k, 0)).to_vec();
        fight.insert("ExitPortalLocation", Nbt::IntArray(pos));
    }
    level.insert("DragonFight", Nbt::Compound(fight));
    Ok(())
}
