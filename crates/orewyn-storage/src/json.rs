//! JSON as NBT and back, for the worlds that are upgraded and for loot.

use crate::wire::{Encode, Nbt, NbtCompound};
use serde_json::Value;

use crate::storage::upgrade::nbt_list;

/// JSON as vanilla converts it: the smallest number type that holds the value.
pub fn from_json(value: &Value) -> Option<Nbt> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(b) => Nbt::Byte(i8::from(*b)),
        Value::Number(n) => number(n)?,
        Value::String(s) => Nbt::String(s.clone()),
        Value::Array(items) => nbt_list(items.iter().filter_map(from_json).collect()),
        // Sorted, so the result does not depend on the `preserve_order` feature of serde_json.
        Value::Object(map) => {
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_by_key(|(k, _)| k.as_str());
            let mut c = NbtCompound::new();
            for (key, v) in entries {
                if let Some(v) = from_json(v) {
                    c.insert(key.as_str(), v);
                }
            }
            Nbt::Compound(c)
        }
    })
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "a number gets the narrowest tag that holds it exactly"
)]
fn number(n: &serde_json::Number) -> Option<Nbt> {
    let integer = n.as_i64().or_else(|| {
        let d = n.as_f64()?;
        (d.fract() == 0.0 && d.abs() < i64::MAX as f64).then_some(d as i64)
    });
    if let Some(v) = integer {
        return Some(if let Ok(b) = i8::try_from(v) {
            Nbt::Byte(b)
        } else if let Ok(s) = i16::try_from(v) {
            Nbt::Short(s)
        } else {
            i32::try_from(v).map_or(Nbt::Long(v), Nbt::Int)
        });
    }
    let d = n.as_f64()?;
    Some(if f64::from(d as f32) == d {
        Nbt::Float(d as f32)
    } else {
        Nbt::Double(d)
    })
}

/// [`from_json`] in the bytes of network NBT.
#[must_use]
pub fn to_nbt_bytes(value: &Value) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    from_json(value)?.encode(&mut bytes);
    Some(bytes)
}

/// NBT as JSON, as vanilla converts it: every number type becomes a number.
pub fn to_json(nbt: &Nbt) -> Value {
    match nbt {
        Nbt::Byte(v) => (*v).into(),
        Nbt::Short(v) => (*v).into(),
        Nbt::Int(v) => (*v).into(),
        Nbt::Long(v) => (*v).into(),
        Nbt::Float(v) => f64::from(*v).into(),
        Nbt::Double(v) => (*v).into(),
        Nbt::String(s) => s.clone().into(),
        Nbt::ByteArray(a) => a.clone().into(),
        Nbt::IntArray(a) => a.clone().into(),
        Nbt::LongArray(a) => a.clone().into(),
        Nbt::List(list) => list.items().iter().map(to_json).collect(),
        Nbt::Compound(c) => {
            let entries = c.iter().map(|(k, v)| (k.to_owned(), to_json(v)));
            Value::Object(entries.collect())
        }
    }
}
