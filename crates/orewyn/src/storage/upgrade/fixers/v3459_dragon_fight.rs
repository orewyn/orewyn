//! 3459: the dragon fight is at the top of `level.dat`, and its portal is an int array.

use crate::protocol::{Nbt, NbtCompound};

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
    let compound = |c: &NbtCompound, key: &str| {
        c.get(key)
            .and_then(Nbt::as_compound)
            .cloned()
            .unwrap_or_default()
    };
    let end = compound(&compound(level, "DimensionData"), "1");
    let mut fight = compound(&end, "DragonFight");
    if let Some(Nbt::Compound(p)) = fight.get("ExitPortalLocation") {
        let pos = ["X", "Y", "Z"].map(|k| int_or(p, k, 0)).to_vec();
        fight.insert("ExitPortalLocation", Nbt::IntArray(pos));
    }
    level.insert("DragonFight", Nbt::Compound(fight));
    Ok(())
}
