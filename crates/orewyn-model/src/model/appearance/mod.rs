//! How the keys of an entity's appearance (colour, variant, shorn, tamed) become its
//! synchronised data: for the looks of NPCs that plugins set and for the mobs that a
//! vanilla world holds.

mod names;
mod table;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use orewyn_shared::world::SavedPlaced;
use orewyn_shared::world::tag::Tag;

use super::{Metadata, MetadataValue, VariantRegistry};

#[cfg(feature = "instance")]
pub use names::AGEABLE;
pub use names::{DYES, FISH};
pub use table::{Form, Out, row, villager};

/// What a bucket keeps of a mob.
#[derive(Debug, Clone, Copy)]
pub struct Bucketed<'a> {
    /// The network NBT that the mob was loaded with or left a bucket with.
    pub nbt: &'a [u8],
    /// What clients see of it.
    pub metadata: &'a [Metadata],
    /// Below 0 a baby.
    pub age: i32,
}

/// Reads how a stored entity looks, and moves a mob's looks into and out of a bucket.
pub trait AppearanceFormat {
    /// The components of the item of a bucket that holds a mob of the type `kind`: its
    /// name and looks, and its age.
    fn bucketed(&self, kind: &str, mob: &Bucketed<'_>) -> Vec<u8>;

    /// The network NBT of the mob that leaves a bucket whose item has `components`, and
    /// its age.
    fn unbucketed(&self, kind: &str, components: &[u8]) -> (Vec<u8>, i32);

    /// The synchronised data that shows what the network NBT `nbt` of an entity of the
    /// type `kind`, without `minecraft:`, says about its looks and name.
    fn appearance(&self, kind: &str, nbt: &[u8]) -> Vec<Metadata>;

    /// The new armour stand `stand` with what `data`, entity NBT from an item, says of it.
    /// `None` if the two make no stand.
    fn stand_with(&self, stand: &SavedPlaced, data: &[u8]) -> Option<SavedPlaced>;
}

/// The name that the number `n` stands for in a key of a kind.
#[must_use]
pub fn name_of(kind: &str, key: &str, n: i32) -> Option<&'static str> {
    match row(kind, key)?.form {
        Form::Choice(names, _) => names.get(usize::try_from(n).ok()?).copied(),
        Form::Numbered(choices) => choices.iter().find(|c| c.1 == n).map(|c| c.0),
        _ => None,
    }
}

/// The number that the name or number of a key stands for.
#[must_use]
pub fn number(form: &Form, tag: &Tag) -> Option<i32> {
    match (form, tag) {
        (Form::Flag(bit), Tag::Byte(v)) => Some(if *v == 0 { 0 } else { i32::from(*bit) }),
        (Form::Choice(names, shift), Tag::String(name)) => {
            let at = names.iter().position(|n| n == name)?;
            Some(i32::try_from(at).ok()? << shift)
        }
        (Form::Numbered(choices), Tag::String(name)) => {
            choices.iter().find(|(n, _)| n == name).map(|&(_, v)| v)
        }
        (Form::Int(low, high), Tag::Int(v)) if (low..=high).contains(&v) => Some(*v),
        _ => None,
    }
}

fn variant(registry: VariantRegistry, names: &[&str], tag: &Tag) -> Option<MetadataValue> {
    let Tag::String(name) = tag else { return None };
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    names
        .contains(&name)
        .then(|| MetadataValue::Variant(registry, name.into()))
}

/// The values of the keys of one entity. Keys that share one index add up: a sheep's
/// colour and its shorn flag.
#[derive(Debug, Default)]
pub struct Packed {
    bits: BTreeMap<u8, (Out, i32)>,
    values: Vec<Metadata>,
}

impl Packed {
    /// Sets the bits of `value` at `index`.
    pub fn bits(&mut self, index: u8, out: Out, value: i32) {
        self.bits.entry(index).or_insert((out, 0)).1 |= value;
    }

    /// A value that shares its index with no other.
    pub fn value(&mut self, index: u8, value: MetadataValue) {
        self.values.push((index, value));
    }

    /// Takes what the key of a kind stands for. `None` for a key that the kind lacks,
    /// `Some(false)` for a value that the key does not take.
    pub fn key(&mut self, kind: &str, key: &str, tag: &Tag) -> Option<bool> {
        let row = row(kind, key)?;
        if let Form::Variant(registry, names) = row.form {
            let value = variant(registry, names, tag);
            return Some(value.map(|v| self.value(row.index, v)).is_some());
        }
        let value = number(&row.form, tag);
        Some(value.map(|v| self.bits(row.index, row.out, v)).is_some())
    }

    /// The entity data of everything written.
    #[must_use]
    pub fn finish(self) -> Vec<Metadata> {
        let mut all = self.values;
        all.extend(self.bits.into_iter().map(|(index, (out, value))| {
            let value = match out {
                // A set of 8 flags: the lowest byte.
                Out::Byte => MetadataValue::Byte(i8::from_le_bytes([value.to_le_bytes()[0]])),
                Out::Int => MetadataValue::Int(value),
                Out::Bool => MetadataValue::Bool(value != 0),
                Out::ArmadilloState => MetadataValue::ArmadilloState(value.to_le_bytes()[0]),
            };
            (index, value)
        }));
        all
    }
}
