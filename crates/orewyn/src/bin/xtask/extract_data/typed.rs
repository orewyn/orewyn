//! NBT as JSON that keeps the tag types, which `orewyn_shared::world::Tag::from_json` reads: each value
//! is an object with its type name as the one key, such as `{"long": 5}`.

use orewyn::protocol::{Nbt, NbtCompound};
use serde_json::{Map, Value, json};

/// One value as typed JSON.
pub fn value(tag: &Nbt) -> Value {
    match tag {
        Nbt::Byte(v) => json!({ "byte": v }),
        Nbt::Short(v) => json!({ "short": v }),
        Nbt::Int(v) => json!({ "int": v }),
        Nbt::Long(v) => json!({ "long": v }),
        Nbt::Float(v) => json!({ "float": v }),
        Nbt::Double(v) => json!({ "double": v }),
        Nbt::ByteArray(v) => json!({ "byte_array": v }),
        Nbt::String(v) => json!({ "string": v }),
        Nbt::List(list) => json!({ "list": list.items().iter().map(value).collect::<Vec<_>>() }),
        Nbt::Compound(c) => json!({ "compound": entries(c) }),
        Nbt::IntArray(v) => json!({ "int_array": v }),
        Nbt::LongArray(v) => json!({ "long_array": v }),
    }
}

/// The entries of a compound, each value as typed JSON.
pub fn entries(compound: &NbtCompound) -> Value {
    Value::Object(
        compound
            .iter()
            .map(|(name, tag)| (name.to_owned(), value(tag)))
            .collect::<Map<_, _>>(),
    )
}
