//! The typed NBT fields of entities: reading them out of a compound, and writing them back.

use crate::wire::{Nbt, NbtCompound, NbtList};

use super::Entity;

/// A value with one NBT form. Another form is not read, so it is kept as it is.
pub(crate) trait Field: Sized {
    /// The value, if the tag has the form vanilla writes.
    fn from_nbt(nbt: &Nbt) -> Option<Self>;
    /// The tag.
    fn to_nbt(&self) -> Nbt;
}

/// Sets `name`, if there is a value.
pub(crate) fn put<T: Field>(out: &mut NbtCompound, name: &str, value: Option<&T>) {
    if let Some(value) = value {
        out.insert(name, value.to_nbt());
    }
}

/// A compound being read, which remembers the names that were understood.
pub(crate) struct Fields<'a> {
    source: &'a NbtCompound,
    taken: Vec<&'static str>,
}

impl<'a> Fields<'a> {
    pub(crate) const fn new(source: &'a NbtCompound) -> Self {
        Self {
            source,
            taken: Vec::new(),
        }
    }

    /// The field `name`, if present in its vanilla form.
    pub(crate) fn take<T: Field>(&mut self, name: &'static str) -> Option<T> {
        let value = T::from_nbt(self.source.get(name)?)?;
        self.taken.push(name);
        Some(value)
    }

    /// Everything that was not taken.
    pub(crate) fn rest(self) -> NbtCompound {
        let mut out = NbtCompound::new();
        let rest = self.source.iter();
        let rest = rest.filter(|(name, _)| !self.taken.contains(name));
        out.extend(rest.map(|(name, value)| (name.to_owned(), value.clone())));
        out
    }
}

macro_rules! scalar {
    ($ty:ty, $variant:ident) => {
        impl Field for $ty {
            fn from_nbt(nbt: &Nbt) -> Option<Self> {
                match nbt {
                    Nbt::$variant(v) => Some(v.clone()),
                    _ => None,
                }
            }

            fn to_nbt(&self) -> Nbt {
                Nbt::$variant(self.clone())
            }
        }
    };
}

scalar!(i8, Byte);
scalar!(i16, Short);
scalar!(i32, Int);
scalar!(i64, Long);
scalar!(f32, Float);
scalar!(f64, Double);
scalar!(String, String);
scalar!(NbtCompound, Compound);

/// Any tag: a text component, or a value with more than one form.
impl Field for Nbt {
    fn from_nbt(nbt: &Nbt) -> Option<Self> {
        Some(nbt.clone())
    }

    fn to_nbt(&self) -> Nbt {
        self.clone()
    }
}

/// A byte that is 0 or 1. Another byte is kept as it is.
impl Field for bool {
    fn from_nbt(nbt: &Nbt) -> Option<Self> {
        match nbt {
            Nbt::Byte(0) => Some(false),
            Nbt::Byte(1) => Some(true),
            _ => None,
        }
    }

    fn to_nbt(&self) -> Nbt {
        Nbt::Byte(i8::from(*self))
    }
}

/// An int array of a fixed length: a UUID or a position.
impl<const N: usize> Field for [i32; N] {
    fn from_nbt(nbt: &Nbt) -> Option<Self> {
        match nbt {
            Nbt::IntArray(v) => v.as_slice().try_into().ok(),
            _ => None,
        }
    }

    fn to_nbt(&self) -> Nbt {
        Nbt::IntArray(self.to_vec())
    }
}

/// A non-empty list whose items all have the form of `T`. An empty list is kept as it is.
fn list<T: Field>(nbt: &Nbt) -> Option<Vec<T>> {
    match nbt {
        Nbt::List(list) if !list.items().is_empty() => {
            list.items().iter().map(T::from_nbt).collect()
        }
        _ => None,
    }
}

fn to_list<T: Field>(items: &[T]) -> Nbt {
    // The items have one type, so the list cannot be mixed.
    Nbt::List(NbtList::new(items.iter().map(T::to_nbt).collect()).unwrap_or_default())
}

/// Doubles of a fixed number: `Pos` and `Motion`.
impl<const N: usize> Field for [f64; N] {
    fn from_nbt(nbt: &Nbt) -> Option<Self> {
        list(nbt)?.try_into().ok()
    }

    fn to_nbt(&self) -> Nbt {
        to_list(self)
    }
}

/// Floats of a fixed number: `Rotation`.
impl<const N: usize> Field for [f32; N] {
    fn from_nbt(nbt: &Nbt) -> Option<Self> {
        list(nbt)?.try_into().ok()
    }

    fn to_nbt(&self) -> Nbt {
        to_list(self)
    }
}

impl Field for Vec<String> {
    fn from_nbt(nbt: &Nbt) -> Option<Self> {
        list(nbt)
    }

    fn to_nbt(&self) -> Nbt {
        to_list(self)
    }
}

impl Field for Entity {
    fn from_nbt(nbt: &Nbt) -> Option<Self> {
        nbt.as_compound().map(Self::decode)
    }

    fn to_nbt(&self) -> Nbt {
        Nbt::Compound(self.encode())
    }
}

impl Field for Vec<Entity> {
    fn from_nbt(nbt: &Nbt) -> Option<Self> {
        list(nbt)
    }

    fn to_nbt(&self) -> Nbt {
        to_list(self)
    }
}

/// Declares a struct of optional NBT fields with its `read` and `write`.
macro_rules! nbt_fields {
    ($(#[$meta:meta])* $name:ident { $($(#[$doc:meta])* $field:ident: $ty:ty = $key:literal,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default, PartialEq)]
        pub struct $name {
            $($(#[$doc])* pub $field: Option<$ty>,)*
        }

        impl $name {
            pub(super) fn read(fields: &mut super::fields::Fields<'_>) -> Self {
                Self { $($field: fields.take($key),)* }
            }

            pub(super) fn write(&self, out: &mut crate::wire::NbtCompound) {
                $(super::fields::put(out, $key, self.$field.as_ref());)*
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// An entity of a file can have as many names as a chunk (#1828).
    #[test]
    fn the_rest_of_an_entity_of_many_keys_is_taken_at_once() {
        let mut source = NbtCompound::new();
        source.extend((0..300_000).map(|i| (format!("mod:{i}"), Nbt::Int(i))));
        let started = Instant::now();
        assert_eq!(Fields::new(&source).rest(), source);
        assert!(started.elapsed() < Duration::from_secs(30), "{started:?}");
    }
}
