//! The block tests of `can_break` and `can_place_on`.

use crate::protocol::generated::types::{
    BlockPredicate, ComponentPredicate, PropertyMatcher, PropertyRange,
};
use crate::protocol::{BoundedString, Either, Nbt, NbtCompound, PrefixedVec, VarInt, snbt};

use crate::edge::components::form::{Field, Opt, Record, Std, Stored, record, stored_record};
use crate::edge::components::refs::Set;
use crate::edge::components::registries::Registries;
use crate::edge::components::table;

record!(PropertyRange {
    min: Opt(Std),
    max: Opt(Std),
});

/// The states are one compound from property name to value or range.
fn load_states(nbt: &Nbt, regs: &Registries) -> Option<PrefixedVec<PropertyMatcher>> {
    let matchers = nbt
        .as_compound()?
        .iter()
        .map(|(name, value)| {
            let value = match value {
                Nbt::String(_) => Either::Left(BoundedString::load(value, regs)?),
                _ => Either::Right(PropertyRange::load(value, regs)?),
            };
            Some(PropertyMatcher {
                name: BoundedString::new(name).ok()?,
                value,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    PrefixedVec::new(matchers).ok()
}

fn save_states(matchers: &[PropertyMatcher], regs: &Registries) -> Option<Nbt> {
    let mut out = NbtCompound::new();
    for m in matchers {
        let value = match &m.value {
            Either::Left(exact) => exact.save(regs)?,
            Either::Right(range) => range.save(regs)?,
        };
        out.insert(m.name.as_str(), value);
    }
    Some(Nbt::Compound(out))
}

/// A predicate type, or a component type whose presence is enough.
fn load_partial(name: &str, value: &Nbt, regs: &Registries) -> Option<ComponentPredicate> {
    let kind = match regs.id("data_component_predicate_type", name) {
        Some(id) => Either::Left(VarInt(id)),
        None => Either::Right(VarInt(regs.id("data_component_type", name)?)),
    };
    Some(ComponentPredicate {
        kind,
        value: value.clone(),
    })
}

impl Record for BlockPredicate {
    fn put(&self, into: &mut NbtCompound, regs: &Registries) -> Option<()> {
        Opt(Set("block")).put(into, "blocks", &self.blocks, regs)?;
        if let Some(states) = &self.properties {
            into.insert("state", save_states(states, regs)?);
        }
        if let Some(nbt) = &self.nbt {
            let text = snbt::write(&Nbt::Compound(nbt.clone()));
            into.insert("nbt", Nbt::String(text));
        }
        let mut exact = NbtCompound::new();
        for component in self.exact_components.iter() {
            let (name, value) = table::save(component, regs)?;
            exact.insert(name, value);
        }
        if exact.iter().next().is_some() {
            into.insert("components", Nbt::Compound(exact));
        }
        let mut partial = NbtCompound::new();
        for p in self.partial_components.iter() {
            let (registry, id) = match &p.kind {
                Either::Left(id) => ("data_component_predicate_type", id),
                Either::Right(id) => ("data_component_type", id),
            };
            partial.insert(regs.name(registry, id.0)?, p.value.clone());
        }
        if partial.iter().next().is_some() {
            into.insert("predicates", Nbt::Compound(partial));
        }
        Some(())
    }

    fn take(from: &NbtCompound, regs: &Registries) -> Option<Self> {
        let properties = match from.get("state") {
            Some(states) => Some(load_states(states, regs)?),
            None => None,
        };
        // Vanilla writes it as text and also reads a compound.
        let nbt = match from.get("nbt") {
            Some(Nbt::String(text)) => Some(snbt::parse(text).ok()?),
            Some(other) => Some(NbtCompound::load(other, regs)?),
            None => None,
        };
        let none = NbtCompound::new();
        let inner = |key| from.get(key).and_then(Nbt::as_compound).unwrap_or(&none);
        let exact = inner("components")
            .iter()
            .map(|(name, value)| table::load(name, value, regs))
            .collect::<Option<Vec<_>>>()?;
        let partial = inner("predicates")
            .iter()
            .map(|(name, value)| load_partial(name, value, regs))
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            blocks: Opt(Set("block")).take(from, "blocks", regs)?,
            properties,
            nbt,
            exact_components: PrefixedVec::new(exact).ok()?,
            partial_components: PrefixedVec::new(partial).ok()?,
        })
    }
}

stored_record!(BlockPredicate);
