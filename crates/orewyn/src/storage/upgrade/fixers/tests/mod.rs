//! One test for each step, on a small hand written piece of NBT.

mod chunk;
mod entity;
mod level;
mod property;

use crate::protocol::{Nbt, NbtCompound, NbtList};
use serde_json::Value;

use crate::storage::upgrade::fixer::{Apply, Fixer};

/// NBT from JSON: booleans are bytes, integers are `Int`, other numbers are
/// `Double`. `{"$long": n}`, `{"$float": x}`, `{"$ints": [..]}` and `{"$longs": [..]}`
/// give the other types.
fn tag(value: &Value) -> Nbt {
    match value {
        Value::Bool(b) => Nbt::Byte(i8::from(*b)),
        Value::Number(n) => n.as_i64().map_or_else(
            || Nbt::Double(n.as_f64().unwrap()),
            |v| Nbt::Int(i32::try_from(v).unwrap()),
        ),
        Value::String(s) => Nbt::String(s.clone()),
        Value::Array(items) => Nbt::List(NbtList::new(items.iter().map(tag).collect()).unwrap()),
        Value::Object(map) => typed(map).unwrap_or_else(|| {
            let mut out = NbtCompound::new();
            for (k, v) in map {
                out.insert(k.clone(), tag(v));
            }
            Nbt::Compound(out)
        }),
        Value::Null => panic!("NBT has no null"),
    }
}

fn typed(map: &serde_json::Map<String, Value>) -> Option<Nbt> {
    let (key, v) = map.iter().next()?;
    let longs = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_i64().unwrap())
            .collect::<Vec<_>>()
    };
    Some(match key.as_str() {
        "$long" => Nbt::Long(v.as_i64().unwrap()),
        #[expect(clippy::cast_possible_truncation, reason = "test data")]
        "$float" => Nbt::Float(v.as_f64().unwrap() as f32),
        "$longs" => Nbt::LongArray(longs(v)),
        "$ints" => Nbt::IntArray(
            longs(v)
                .into_iter()
                .map(|n| i32::try_from(n).unwrap())
                .collect(),
        ),
        _ => return None,
    })
}

pub(super) fn nbt(value: &Value) -> NbtCompound {
    match tag(value) {
        Nbt::Compound(c) => c,
        other => panic!("not a compound: {other:?}"),
    }
}

/// Runs `hook` of `fixer` on `before` and compares with `after`, ignoring key order.
fn check(hook: Option<Apply>, before: &Value, after: &Value) {
    let mut data = nbt(before);
    hook.unwrap()(&mut data).unwrap();
    assert_eq!(sorted(&Nbt::Compound(data)), sorted(&tag(after)));
}

pub(super) fn chunk_step(fixer: &Fixer, before: &Value, after: &Value) {
    check(fixer.chunk, before, after);
}

/// Like [`chunk_step`] for the `Data` compound of `level.dat`.
pub(super) fn level_step(fixer: &Fixer, before: &Value, after: &Value) {
    let data = |d: &Value| serde_json::json!({ "Data": d });
    check(fixer.level, &data(before), &data(after));
}

fn sorted(tag: &Nbt) -> String {
    match tag {
        Nbt::Compound(c) => {
            let mut entries: Vec<String> = c
                .iter()
                .map(|(k, v)| format!("{k}:{}", sorted(v)))
                .collect();
            entries.sort();
            format!("{{{}}}", entries.join(","))
        }
        Nbt::List(l) => format!(
            "[{}]",
            l.items().iter().map(sorted).collect::<Vec<_>>().join(",")
        ),
        other => format!("{other:?}"),
    }
}
