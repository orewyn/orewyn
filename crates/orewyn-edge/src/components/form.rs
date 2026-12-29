//! How a value is stored: the traits, and how the fields of a compound are read and written.

use crate::protocol::{Nbt, NbtCompound};

use super::registries::Registries;

/// A way to store a `T`. `None` means that the NBT or the value is not one vanilla has.
pub(super) trait Form<T> {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<T>;
    fn save(&self, value: &T, regs: &Registries) -> Option<Nbt>;
}

/// A type with one stored form.
pub(super) trait Stored: Sized {
    fn load(nbt: &Nbt, regs: &Registries) -> Option<Self>;
    fn save(&self, regs: &Registries) -> Option<Nbt>;
}

/// The form of a [`Stored`] type.
#[derive(Debug, Clone, Copy)]
pub(super) struct Std;

impl<T: Stored> Form<T> for Std {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<T> {
        T::load(nbt, regs)
    }

    fn save(&self, value: &T, regs: &Registries) -> Option<Nbt> {
        value.save(regs)
    }
}

/// A struct whose fields are entries of a compound, which other structs can flatten.
pub(super) trait Record: Sized {
    fn put(&self, into: &mut NbtCompound, regs: &Registries) -> Option<()>;
    fn take(from: &NbtCompound, regs: &Registries) -> Option<Self>;
}

/// How one field is stored under its key.
pub(super) trait Field<T> {
    fn put(&self, into: &mut NbtCompound, key: &str, value: &T, regs: &Registries) -> Option<()>;
    fn take(&self, from: &NbtCompound, key: &str, regs: &Registries) -> Option<T>;
}

/// A field that is always there.
pub(super) struct Req<F>(pub F);

impl<T, F: Form<T>> Field<T> for Req<F> {
    fn put(&self, into: &mut NbtCompound, key: &str, value: &T, regs: &Registries) -> Option<()> {
        into.insert(key, self.0.save(value, regs)?);
        Some(())
    }

    fn take(&self, from: &NbtCompound, key: &str, regs: &Registries) -> Option<T> {
        self.0.load(from.get(key)?, regs)
    }
}

/// An optional field.
pub(super) struct Opt<F>(pub F);

impl<T, F: Form<T>> Field<Option<T>> for Opt<F> {
    fn put(
        &self,
        into: &mut NbtCompound,
        key: &str,
        value: &Option<T>,
        regs: &Registries,
    ) -> Option<()> {
        if let Some(value) = value {
            into.insert(key, self.0.save(value, regs)?);
        }
        Some(())
    }

    fn take(&self, from: &NbtCompound, key: &str, regs: &Registries) -> Option<Option<T>> {
        match from.get(key) {
            Some(nbt) => self.0.load(nbt, regs).map(Some),
            None => Some(None),
        }
    }
}

/// A field that vanilla leaves out when it has its default.
pub(super) struct Or<T, F>(pub T, pub F);

impl<T: Clone + PartialEq, F: Form<T>> Field<T> for Or<T, F> {
    fn put(&self, into: &mut NbtCompound, key: &str, value: &T, regs: &Registries) -> Option<()> {
        if *value != self.0 {
            into.insert(key, self.1.save(value, regs)?);
        }
        Some(())
    }

    fn take(&self, from: &NbtCompound, key: &str, regs: &Registries) -> Option<T> {
        match from.get(key) {
            Some(nbt) => self.1.load(nbt, regs),
            None => Some(self.0.clone()),
        }
    }
}

/// A field that vanilla always writes, and reads as its default when it is left out.
pub(super) struct Always<T, F>(pub T, pub F);

impl<T: Clone, F: Form<T>> Field<T> for Always<T, F> {
    fn put(&self, into: &mut NbtCompound, key: &str, value: &T, regs: &Registries) -> Option<()> {
        into.insert(key, self.1.save(value, regs)?);
        Some(())
    }

    fn take(&self, from: &NbtCompound, key: &str, regs: &Registries) -> Option<T> {
        match from.get(key) {
            Some(nbt) => self.1.load(nbt, regs),
            None => Some(self.0.clone()),
        }
    }
}

/// A struct as a compound.
pub(super) fn save_record<T: Record>(value: &T, regs: &Registries) -> Option<Nbt> {
    let mut out = NbtCompound::new();
    value.put(&mut out, regs)?;
    Some(Nbt::Compound(out))
}

/// A struct from a compound.
pub(super) fn load_record<T: Record>(nbt: &Nbt, regs: &Registries) -> Option<T> {
    T::take(nbt.as_compound()?, regs)
}

/// Stores a struct field by field. The key is the field's name unless one is given.
macro_rules! record {
    (@key $field:ident) => { stringify!($field) };
    (@key $field:ident $key:literal) => { $key };
    (@fields $ty:ident { $($field:ident $(as $key:literal)? : $mode:expr),+ $(,)? }) => {
        impl $crate::edge::components::form::Record for $ty {
            fn put(
                &self,
                into: &mut crate::protocol::NbtCompound,
                regs: &$crate::edge::components::registries::Registries,
            ) -> Option<()> {
                $($crate::edge::components::form::Field::put(
                    &$mode, into, record!(@key $field $($key)?), &self.$field, regs,
                )?;)+
                Some(())
            }

            fn take(
                from: &crate::protocol::NbtCompound,
                regs: &$crate::edge::components::registries::Registries,
            ) -> Option<Self> {
                Some(Self {
                    $($field: $crate::edge::components::form::Field::take(
                        &$mode, from, record!(@key $field $($key)?), regs,
                    )?,)+
                })
            }
        }
    };
    ($ty:ident $fields:tt) => {
        $crate::edge::components::form::record!(@fields $ty $fields);
        $crate::edge::components::form::stored_record!($ty);
    };
}

/// A [`Record`] is stored as a compound.
macro_rules! stored_record {
    ($ty:ty) => {
        impl $crate::edge::components::form::Stored for $ty {
            fn load(
                nbt: &crate::protocol::Nbt,
                regs: &$crate::edge::components::registries::Registries,
            ) -> Option<Self> {
                $crate::edge::components::form::load_record(nbt, regs)
            }

            fn save(
                &self,
                regs: &$crate::edge::components::registries::Registries,
            ) -> Option<crate::protocol::Nbt> {
                $crate::edge::components::form::save_record(self, regs)
            }
        }
    };
}

/// Stores a schema enum as vanilla's name for it.
macro_rules! names {
    ($ty:ident { $($variant:ident = $name:literal),+ $(,)? }) => {
        impl $crate::edge::components::form::Stored for $ty {
            fn load(
                nbt: &crate::protocol::Nbt,
                _: &$crate::edge::components::registries::Registries,
            ) -> Option<Self> {
                match nbt.as_str()? {
                    $($name => Some(Self::$variant),)+
                    _ => None,
                }
            }

            fn save(
                &self,
                _: &$crate::edge::components::registries::Registries,
            ) -> Option<crate::protocol::Nbt> {
                let name = match self {
                    $(Self::$variant => $name,)+
                };
                Some(crate::protocol::Nbt::String(name.to_owned()))
            }
        }
    };
}

pub(super) use {names, record, stored_record};
