//! NBT with compound keys sorted: two values with the same meaning compare equal.
//! The POI `Records` list is a set in vanilla (written in hash order), so it is sorted too.

// The library's unit tests and the integration tests both include this file.
use super::{Nbt, NbtCompound, NbtList};

/// `nbt` with every compound's keys in order.
pub fn canonical(nbt: &Nbt) -> Nbt {
    match nbt {
        Nbt::Compound(c) => Nbt::Compound(compound(c)),
        Nbt::List(list) => Nbt::List(
            NbtList::new(list.items().iter().map(canonical).collect()).unwrap_or_default(),
        ),
        other => other.clone(),
    }
}

/// `c` with every compound's keys in order.
pub fn compound(c: &NbtCompound) -> NbtCompound {
    let mut entries: Vec<_> = c.iter().collect();
    entries.sort_by_key(|(name, _)| *name);
    entries.into_iter().fold(NbtCompound::new(), |out, (k, v)| {
        let value = match (k, canonical(v)) {
            ("Records", Nbt::List(list)) => {
                let mut items = list.items().to_vec();
                items.sort_by_cached_key(|i| format!("{i:?}"));
                Nbt::List(NbtList::new(items).unwrap_or_default())
            }
            (_, value) => value,
        };
        out.with(k, value)
    })
}
