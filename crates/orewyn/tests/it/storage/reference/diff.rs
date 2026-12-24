//! Where two NBT trees differ. The order of compound keys does not count.

use std::collections::BTreeSet;

use orewyn::protocol::{Nbt, NbtCompound};

fn names<'a>(a: &'a NbtCompound, b: &'a NbtCompound) -> BTreeSet<&'a str> {
    a.iter().chain(b.iter()).map(|(n, _)| n).collect()
}

/// Appends a line to `out` for every difference of `ours` from `vanillas`.
pub fn compare(path: &str, ours: &Nbt, vanillas: &Nbt, out: &mut Vec<String>) {
    match (ours, vanillas) {
        (Nbt::Compound(a), Nbt::Compound(b)) => {
            for name in names(a, b) {
                let path = format!("{path}.{name}");
                match (a.get(name), b.get(name)) {
                    (Some(x), Some(y)) => compare(&path, x, y, out),
                    (x, y) => out.push(format!("{path}: ours {x:?}, vanilla's {y:?}")),
                }
            }
        }
        (Nbt::List(a), Nbt::List(b)) if a.items().len() == b.items().len() => {
            for (i, (x, y)) in a.items().iter().zip(b.items()).enumerate() {
                compare(&format!("{path}[{i}]"), x, y, out);
            }
        }
        _ if ours == vanillas => {}
        _ => out.push(format!("{path}: ours {ours:?}, vanilla's {vanillas:?}")),
    }
}
