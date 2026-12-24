//! 2967: the structure settings of a generator are one map of structure sets.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;
use crate::storage::upgrade::nbt_values::values;
use crate::storage::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, level)),
    ..Fixer::new(2967, "flatten the structure settings")
};

fn with_type(c: &NbtCompound, kind: &str) -> NbtCompound {
    c.clone().with("type", Nbt::String(kind.to_owned()))
}

fn flatten(settings: &mut NbtCompound) -> Result<(), FixError> {
    let Some(old) = settings.get("structures").and_then(Nbt::as_compound) else {
        return Ok(());
    };
    let stronghold = old.get("stronghold").and_then(Nbt::as_compound);
    let stronghold = stronghold.map(|s| with_type(s, "minecraft:concentric_rings"));
    let mut sets = old.get("structures").and_then(Nbt::as_compound).cloned();
    let sets = sets.get_or_insert_default();
    let names: Vec<String> = sets.iter().map(|(n, _)| n.to_owned()).collect();
    for name in names {
        child(sets, &name, |set| {
            *set = with_type(set, "minecraft:random_spread");
            Ok(())
        })?;
    }
    if let Some(s) = stronghold {
        sets.insert("minecraft:stronghold", Nbt::Compound(s));
    }
    settings.insert("structures", Nbt::Compound(sets.clone()));
    Ok(())
}

fn level(level: &mut NbtCompound) -> Result<(), FixError> {
    child(level, "WorldGenSettings", |w| {
        values(w, "dimensions", |d| {
            child(d, "generator", |g| child(g, "settings", flatten))
        })
    })
}
