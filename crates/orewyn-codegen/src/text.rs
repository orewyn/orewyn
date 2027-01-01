//! Which packets can carry text from a player, for the check of `cargo xtask check`.

use std::collections::{BTreeMap, BTreeSet};

use crate::schema::{Field, Schema, TypeDef};
use crate::ty::{Prim, Ty};

/// The state and name of every serverbound packet of `states` that can carry a string, a text,
/// bytes, NBT or an item.
#[must_use]
pub fn serverbound_with_text<'a>(
    schema: &'a Schema,
    states: &[&str],
) -> BTreeSet<(&'a str, &'a str)> {
    let types: Types<'a> = schema.types.iter().map(|t| (t.name(), t)).collect();
    schema
        .packets
        .iter()
        .filter(|p| p.direction == "serverbound" && states.contains(&p.state.as_str()))
        .filter(|p| fields_carry(&p.fields, &types, &mut BTreeSet::new()))
        .map(|p| (p.state.as_str(), p.name.as_str()))
        .collect()
}

type Types<'a> = BTreeMap<&'a str, &'a TypeDef>;

fn fields_carry<'a>(fields: &'a [Field], types: &Types<'a>, seen: &mut BTreeSet<&'a str>) -> bool {
    fields.iter().any(|f| carries_text(&f.ty, types, seen))
}

/// Whether a value of `ty` can hold a string, a text, bytes, NBT or an item. `seen` holds the
/// named types that were looked at, so that a type that holds itself ends.
fn carries_text<'a>(ty: &'a Ty, types: &Types<'a>, seen: &mut BTreeSet<&'a str>) -> bool {
    match ty {
        Ty::String(_) | Ty::Json(_) | Ty::Bytes(_) | Ty::Rest(_) => true,
        Ty::Prim(p) => matches!(
            p,
            Prim::Text | Prim::Nbt | Prim::NbtCompound | Prim::OptionalNbt
        ),
        // An item has names and lore, also where the schema keeps only their hashes.
        Ty::Named(name) if name.contains("Item") => true,
        Ty::Named(name) => {
            seen.insert(name) && named_carries(types.get(name.as_str()), types, seen)
        }
        Ty::Option(t)
        | Ty::Array(t, _)
        | Ty::Fixed(t, _)
        | Ty::Boxed(t)
        | Ty::IdOr(t)
        | Ty::Delimited(t)
        | Ty::LengthPrefixed(t, _)
        | Ty::IfFlag(t, _)
        | Ty::Terminated(t, ..)
        | Ty::Chained(t, _)
        | Ty::MaskedArray(t, _) => carries_text(t, types, seen),
        Ty::Either(a, b) | Ty::Patch(a, b) => {
            carries_text(a, types, seen) || carries_text(b, types, seen)
        }
        // A tag name or numbers.
        Ty::IdSet | Ty::FixedBitSet(_) | Ty::Flags(_) | Ty::Flag(_) => false,
    }
}

fn named_carries<'a>(
    def: Option<&&'a TypeDef>,
    types: &Types<'a>,
    seen: &mut BTreeSet<&'a str>,
) -> bool {
    match def {
        Some(TypeDef::Struct { fields, .. }) => fields_carry(fields, types, seen),
        Some(TypeDef::Union {
            variants, fallback, ..
        }) => {
            variants
                .iter()
                .any(|v| fields_carry(&v.fields, types, seen))
                || fallback
                    .as_ref()
                    .is_some_and(|f| fields_carry(&f.fields, types, seen))
        }
        Some(TypeDef::Enum { .. } | TypeDef::RegistryId { .. }) | None => false,
    }
}
