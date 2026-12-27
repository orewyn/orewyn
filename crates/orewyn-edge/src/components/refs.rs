//! References to registries: stored by name, sent by ID.

use crate::protocol::{IdOr, IdSet, Identifier, Nbt, NbtCompound, NbtList, VarInt};

use super::form::{Form, Stored};
use super::registries::Registries;
use super::values::entries;

/// An entry of a registry, stored as its name and sent as its ID.
#[derive(Debug, Clone, Copy)]
pub(super) struct Entry(pub &'static str);

impl Form<VarInt> for Entry {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<VarInt> {
        regs.id(self.0, nbt.as_str()?).map(VarInt)
    }

    fn save(&self, id: &VarInt, regs: &Registries) -> Option<Nbt> {
        let name = regs.name(self.0, id.0)?;
        Some(Nbt::String(name.to_owned()))
    }
}

/// A set of registry entries: `#tag`, one name, or a list of names.
#[derive(Debug, Clone, Copy)]
pub(super) struct Set(pub &'static str);

impl Form<IdSet> for Set {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<IdSet> {
        let id = |n: &Nbt| regs.id(self.0, n.as_str()?);
        match nbt {
            Nbt::String(s) => match s.strip_prefix('#') {
                Some(tag) => regs
                    .has_tag(self.0, tag)
                    .then(|| Identifier::new(tag).ok().map(IdSet::Tag))?,
                None => Some(IdSet::Ids(vec![id(nbt)?])),
            },
            _ => entries(nbt)?
                .iter()
                .map(id)
                .collect::<Option<_>>()
                .map(IdSet::Ids),
        }
    }

    fn save(&self, set: &IdSet, regs: &Registries) -> Option<Nbt> {
        let name = |id: &i32| {
            let name = regs.name(self.0, *id)?;
            Some(Nbt::String(name.to_owned()))
        };
        match set {
            IdSet::Tag(tag) => regs
                .has_tag(self.0, tag.as_str())
                .then(|| Nbt::String(format!("#{}", tag.as_str()))),
            IdSet::Ids(ids) => {
                if let [one] = ids.as_slice() {
                    name(one)
                } else {
                    let names = ids.iter().map(name).collect::<Option<Vec<_>>>()?;
                    NbtList::new(names).ok().map(Nbt::List)
                }
            }
        }
    }
}

/// A registry entry by its name, or one written out in place.
#[derive(Debug, Clone, Copy)]
pub(super) struct Holder(pub &'static str);

impl<T: Stored> Form<IdOr<T>> for Holder {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<IdOr<T>> {
        match nbt {
            Nbt::String(name) => regs.id(self.0, name).map(IdOr::Id),
            _ => T::load(nbt, regs).map(IdOr::Inline),
        }
    }

    fn save(&self, value: &IdOr<T>, regs: &Registries) -> Option<Nbt> {
        match value {
            IdOr::Id(id) => Entry(self.0).save(&VarInt(*id), regs),
            IdOr::Inline(inline) => inline.save(regs),
        }
    }
}

/// A compound with one entry around a value.
pub(super) struct Under<F>(pub &'static str, pub F);

impl<T, F: Form<T>> Form<T> for Under<F> {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<T> {
        self.1.load(nbt.as_compound()?.get(self.0)?, regs)
    }

    fn save(&self, value: &T, regs: &Registries) -> Option<Nbt> {
        let value = self.1.save(value, regs)?;
        Some(Nbt::Compound(NbtCompound::new().with(self.0, value)))
    }
}
