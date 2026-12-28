//! The forms of single values: numbers, text, lists and references to registries.

use crate::protocol::{
    BoundedString, Identifier, Nbt, NbtCompound, NbtList, PrefixedVec, TextComponent, Uuid, VarInt,
};

use super::form::{Form, Stored};
use super::registries::Registries;

/// Any number, as vanilla's codecs take it.
pub(super) fn number(nbt: &Nbt) -> Option<f64> {
    match nbt {
        Nbt::Byte(v) => Some((*v).into()),
        Nbt::Short(v) => Some((*v).into()),
        Nbt::Int(v) => Some((*v).into()),
        #[allow(clippy::cast_precision_loss, reason = "no component holds such a long")]
        Nbt::Long(v) => Some(*v as f64),
        Nbt::Float(v) => Some((*v).into()),
        Nbt::Double(v) => Some(*v),
        _ => None,
    }
}

pub(super) fn whole(nbt: &Nbt) -> Option<i32> {
    match nbt {
        Nbt::Byte(v) => Some((*v).into()),
        Nbt::Short(v) => Some((*v).into()),
        Nbt::Int(v) => Some(*v),
        Nbt::Long(v) => i32::try_from(*v).ok(),
        _ => None,
    }
}

impl Stored for bool {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        whole(nbt).map(|v| v != 0)
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(Nbt::Byte((*self).into()))
    }
}

impl Stored for i32 {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        whole(nbt)
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(Nbt::Int(*self))
    }
}

impl Stored for VarInt {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        whole(nbt).map(VarInt)
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(Nbt::Int(self.0))
    }
}

impl Stored for f32 {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla reads it as a float"
    )]
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        number(nbt).map(|v| v as f32)
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(Nbt::Float(*self))
    }
}

impl Stored for f64 {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        number(nbt)
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(Nbt::Double(*self))
    }
}

impl Stored for NbtCompound {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        nbt.as_compound().cloned()
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(Nbt::Compound(self.clone()))
    }
}

impl Stored for TextComponent {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        Self::from_nbt(nbt.clone()).ok()
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(self.as_nbt().clone())
    }
}

impl Stored for Identifier {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        Self::new(nbt.as_str()?).ok()
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(Nbt::String(self.as_str().to_owned()))
    }
}

impl<const MAX: usize> Stored for BoundedString<MAX> {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        Self::new(nbt.as_str()?).ok()
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(Nbt::String(self.as_str().to_owned()))
    }
}

impl Stored for Uuid {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        let Nbt::IntArray(parts) = nbt else {
            return None;
        };
        let parts: [i32; 4] = parts.as_slice().try_into().ok()?;
        let joined = parts
            .iter()
            .fold(0_u128, |all, p| (all << 32) | u128::from(p.cast_unsigned()));
        Some(Self::from_u128(joined))
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        let bytes = self.as_bytes();
        let part = |at: usize| {
            let four = bytes.get(at..at + 4)?.try_into().ok()?;
            Some(i32::from_be_bytes(four))
        };
        Some(Nbt::IntArray(vec![part(0)?, part(4)?, part(8)?, part(12)?]))
    }
}

/// The entries of a list, which vanilla may also write as an array of numbers. A list of
/// several types holds compounds, with what is no compound under an empty key.
pub(super) fn entries(nbt: &Nbt) -> Option<Vec<Nbt>> {
    match nbt {
        Nbt::List(list) => Some(list.items().iter().map(unwrapped).cloned().collect()),
        Nbt::IntArray(items) => Some(items.iter().copied().map(Nbt::Int).collect()),
        Nbt::ByteArray(items) => Some(items.iter().copied().map(Nbt::Byte).collect()),
        _ => None,
    }
}

/// An item of a list, out of the compound that holds it in a list of several types.
pub(super) fn unwrapped(item: &Nbt) -> &Nbt {
    match item.as_compound() {
        Some(c) if c.iter().count() == 1 => c.get("").unwrap_or(item),
        _ => item,
    }
}

/// A list of these entries, wrapped as vanilla does when their types differ.
fn list(items: Vec<Nbt>) -> Option<Nbt> {
    if let Ok(list) = NbtList::new(items.clone()) {
        return Some(Nbt::List(list));
    }
    let wrapped = items.into_iter().map(|item| match item {
        Nbt::Compound(_) => item,
        other => Nbt::Compound(NbtCompound::new().with("", other)),
    });
    NbtList::new(wrapped.collect()).ok().map(Nbt::List)
}

/// A list whose entries all have one form.
pub(super) struct Each<F>(pub F);

impl<T, F: Form<T>, const MAX: usize> Form<PrefixedVec<T, MAX>> for Each<F> {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<PrefixedVec<T, MAX>> {
        let items = entries(nbt)?
            .iter()
            .map(|n| self.0.load(n, regs))
            .collect::<Option<Vec<_>>>()?;
        PrefixedVec::new(items).ok()
    }

    fn save(&self, value: &PrefixedVec<T, MAX>, regs: &Registries) -> Option<Nbt> {
        let items = value
            .iter()
            .map(|v| self.0.save(v, regs))
            .collect::<Option<Vec<_>>>()?;
        list(items)
    }
}

impl<T: Stored, const MAX: usize> Stored for PrefixedVec<T, MAX> {
    fn load(nbt: &Nbt, regs: &Registries) -> Option<Self> {
        Each(super::form::Std).load(nbt, regs)
    }

    fn save(&self, regs: &Registries) -> Option<Nbt> {
        Each(super::form::Std).save(self, regs)
    }
}

/// A number that vanilla stores as a byte without a sign.
pub(super) struct Unsigned;

impl Form<VarInt> for Unsigned {
    fn load(&self, nbt: &Nbt, _: &Registries) -> Option<VarInt> {
        let value = whole(nbt)?;
        // A byte has no sign here: -1 is 255.
        let value = match nbt {
            Nbt::Byte(v) => i32::from(v.cast_unsigned()),
            _ => value,
        };
        Some(VarInt(value))
    }

    fn save(&self, value: &VarInt, _: &Registries) -> Option<Nbt> {
        let byte = u8::try_from(value.0).ok()?;
        Some(Nbt::Byte(byte.cast_signed()))
    }
}
