//! One case for each step, written as JSON. Number types are not compared here; the
//! reference worlds and the componentization tests check them.

use crate::protocol::{Nbt, NbtCompound};
use serde_json::{Value, json};

use super::apply;
use crate::storage::upgrade::fixer::Fixer;

mod blocks;
mod components;
mod items;
mod text;

fn nbt(value: &Value) -> Nbt {
    let mut tag = Nbt::String(value.to_string());
    super::text::unflatten(&mut tag);
    tag
}

/// Numbers as `f64`, and mixed lists unwrapped.
fn back(tag: &Nbt) -> Value {
    let number = |v: &dyn std::fmt::Display| json!(v.to_string().parse::<f64>().unwrap());
    match tag {
        Nbt::Byte(v) => number(v),
        Nbt::Short(v) => number(v),
        Nbt::Int(v) => number(v),
        Nbt::Long(v) => number(v),
        Nbt::Float(v) => number(v),
        Nbt::Double(v) => number(v),
        Nbt::String(v) => json!(v),
        Nbt::ByteArray(v) => v.iter().map(|v| number(v)).collect(),
        Nbt::IntArray(v) => v.iter().map(|v| number(v)).collect(),
        Nbt::LongArray(v) => v.iter().map(|v| number(v)).collect(),
        Nbt::List(v) => v.items().iter().map(back).collect(),
        Nbt::Compound(c) => match (c.get(""), c.iter().count()) {
            (Some(inner), 1) => back(inner),
            _ => Value::Object(c.iter().map(|(k, v)| (k.into(), back(v))).collect()),
        },
    }
}

/// Checks what `step` makes of a block entity.
#[expect(clippy::needless_pass_by_value, reason = "`json!` makes values")]
fn block(step: &Fixer, input: Value, expected: Value) {
    let Nbt::Compound(mut data) = nbt(&input) else {
        panic!("not a compound: {input}");
    };
    apply(step, &mut data).unwrap();
    let data: NbtCompound = data;
    assert_eq!(
        back(&Nbt::Compound(data)),
        back(&nbt(&expected)),
        "{}",
        step.name
    );
}

/// Checks what `step` makes of an item stack in a chest.
#[expect(clippy::needless_pass_by_value, reason = "`json!` makes values")]
fn item(step: &Fixer, input: Value, expected: Value) {
    block(
        step,
        json!({"id": "minecraft:chest", "Items": [input]}),
        json!({"id": "minecraft:chest", "Items": [expected]}),
    );
}
