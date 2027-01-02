//! How the keys of an entity's appearance (colour, variant, shorn, tamed) become its
//! synchronised data: for the looks of NPCs that plugins set and for the mobs that a
//! vanilla world holds.

mod mob;
mod names;
mod table;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use orewyn_shared::world::tag::Tag;
use orewyn_shared::world::{BlockRegistry, SavedCart, SavedPlaced};

use super::{Metadata, MetadataValue, VariantRegistry};

pub use mob::mob_looks;
#[cfg(feature = "instance")]
pub use names::AGEABLE;
pub use names::{DYES, FISH, POSES};
pub use table::{Form, Out, row, villager};

/// Reads how a stored entity looks, and gives a mob its looks back from a bucket.
pub trait AppearanceFormat {
    /// The network NBT of the mob that leaves a bucket whose item has `components`, and
    /// its age.
    fn unbucketed(&self, kind: &str, components: &[u8]) -> (Vec<u8>, i32);

    /// The synchronised data that shows what the network NBT `nbt` of an entity of the
    /// type `kind`, without `minecraft:`, says about its looks and name.
    fn appearance(&self, kind: &str, nbt: &[u8]) -> Vec<Metadata>;

    /// The placed entity `stand`, such as a new armour stand or item frame, with what `data` says of it,
    /// such as the entity NBT from an item. Its saved data is then whole. `None` if the two
    /// make no placed entity.
    fn stand_with(&self, stand: &SavedPlaced, data: &[u8]) -> Option<SavedPlaced>;

    /// The new minecart `cart` with what `data`, entity NBT from an item, says of it. `None`
    /// if the two make no cart.
    fn cart_with(&self, cart: &SavedCart, data: &[u8]) -> Option<SavedCart>;

    /// The block state that the saved `carriedBlockState` of the network NBT `nbt` of an
    /// enderman names. `None` for none, air and a name that `blocks` lacks.
    fn carried_block(&self, blocks: &BlockRegistry, nbt: &[u8]) -> Option<u32>;

    /// `nbt` with the `carriedBlockState` of the block state `state`; without it for 0,
    /// air, and as it was for a state that `blocks` lacks.
    fn with_carried_block(&self, blocks: &BlockRegistry, nbt: &[u8], state: u32) -> Vec<u8>;

    /// The saved compound of a minecart as network NBT. `None` for a cart that cannot be
    /// written.
    fn cart_data(&self, cart: &SavedCart) -> Option<Vec<u8>>;

    /// The minecart that a whole saved compound describes. `None` if it names none.
    fn cart_of_data(&self, data: &[u8]) -> Option<SavedCart>;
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

/// The name of the variant that a mob of the type `kind` with `metadata` was given; `None`
/// for one that was given none, or whose type has none.
#[must_use]
pub fn variant_of<'a>(kind: &str, metadata: &'a [Metadata]) -> Option<&'a str> {
    let index = row(kind, "variant")?.index;
    match &metadata.iter().find(|(i, _)| *i == index)?.1 {
        MetadataValue::Variant(_, name) => Some(name),
        MetadataValue::Int(n) => name_of(kind, "variant", *n),
        _ => None,
    }
}

/// The dye colour that a mob of the type `kind` with `metadata` shows; `None` for a type
/// without one, and for a shulker that was not dyed.
#[must_use]
pub fn color_of(kind: &str, metadata: &[Metadata]) -> Option<&'static str> {
    // A horse has a `color` too, which is its coat and no dye.
    let bits = match kind {
        "sheep" => byte_of(kind, "color", metadata).unwrap_or(0) & 0x0f,
        "shulker" => byte_of(kind, "color", metadata)?,
        _ => return None,
    };
    DYES.get(usize::from(bits)).copied()
}

/// Whether a mob of the type `kind` with `metadata` shows that it was sheared.
#[must_use]
pub fn is_sheared(kind: &str, metadata: &[Metadata]) -> bool {
    let Some(shorn) = row(kind, "sheared") else {
        return false;
    };
    match shorn.form {
        Form::Flag(bit) => byte_of(kind, "sheared", metadata).is_some_and(|b| b & bit != 0),
        _ => metadata.contains(&(shorn.index, MetadataValue::Bool(true))),
    }
}

/// The byte of data that holds the key of a kind.
fn byte_of(kind: &str, key: &str, metadata: &[Metadata]) -> Option<u8> {
    let index = row(kind, key)?.index;
    match metadata.iter().find(|(i, _)| *i == index)?.1 {
        MetadataValue::Byte(bits) => Some(bits.cast_unsigned()),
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

/// The bits of its value that the key of a row sets; the others are those of other keys.
fn mask(form: &Form) -> i32 {
    match *form {
        Form::Flag(bit) => i32::from(bit),
        Form::Choice(names, shift) => {
            let room = names.len().next_power_of_two();
            (i32::try_from(room).unwrap_or(0) - 1) << shift
        }
        Form::Numbered(_) | Form::Int(..) | Form::Variant(..) => -1,
    }
}

/// The values of the keys of one entity. Keys that share one index add up: a sheep's
/// colour and its shorn flag.
#[derive(Debug, Default)]
pub struct Packed {
    /// By index: how it goes out, the value, and the bits of it that keys set.
    bits: BTreeMap<u8, (Out, i32, i32)>,
    values: Vec<Metadata>,
}

impl Packed {
    /// Sets the bits of `value` at `index`.
    pub fn bits(&mut self, index: u8, out: Out, value: i32) {
        self.masked(index, out, value, value);
    }

    fn masked(&mut self, index: u8, out: Out, value: i32, mask: i32) {
        let entry = self.bits.entry(index).or_insert((out, 0, 0));
        entry.1 |= value;
        entry.2 |= mask;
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
        let set = mask(&row.form);
        Some(
            value
                .map(|v| self.masked(row.index, row.out, v, set))
                .is_some(),
        )
    }

    /// The entity data of everything written.
    #[must_use]
    pub fn finish(self) -> Vec<Metadata> {
        self.finish_over(&[])
    }

    /// As [`finish`](Self::finish), on an entity that shows `current`: the bits that no
    /// key set stay as they are.
    #[must_use]
    pub fn finish_over(self, current: &[Metadata]) -> Vec<Metadata> {
        let mut all = self.values;
        all.extend(self.bits.into_iter().map(|(index, (out, value, set))| {
            let old = current.iter().find(|(i, _)| *i == index);
            let old = old.map_or(0, |(_, v)| match v {
                MetadataValue::Byte(v) => i32::from(v.to_le_bytes()[0]),
                MetadataValue::Int(v) => *v,
                _ => 0,
            });
            let value = (old & !set) | value;
            let value = match out {
                // A set of 8 flags: the lowest byte.
                Out::Byte => MetadataValue::Byte(i8::from_le_bytes([value.to_le_bytes()[0]])),
                Out::Int => MetadataValue::Int(value),
                Out::SnifferState => MetadataValue::SnifferState(value.to_le_bytes()[0]),
                Out::Bool => MetadataValue::Bool(value != 0),
                Out::OptionalBlockState => MetadataValue::OptionalBlockState(value),
                // A client takes a mob for angry until this time: never, or always.
                Out::AngerEnd => MetadataValue::Long(if value != 0 { i64::MAX } else { -1 }),
                Out::Direction => MetadataValue::Direction(value.to_le_bytes()[0]),
                Out::ArmadilloState => MetadataValue::ArmadilloState(value.to_le_bytes()[0]),
                Out::CopperGolemState => MetadataValue::CopperGolemState(value.to_le_bytes()[0]),
                Out::WeatheringCopperState => {
                    MetadataValue::WeatheringCopperState(value.to_le_bytes()[0])
                }
            };
            (index, value)
        }));
        all
    }
}
