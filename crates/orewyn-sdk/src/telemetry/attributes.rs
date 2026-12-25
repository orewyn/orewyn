//! The attributes that a plugin gives to a line, a measurement or a span.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::telemetry::{Attribute, Value};

/// The value of an attribute: made with `into()` from text, a number or a `bool`.
#[derive(Debug, Clone, PartialEq)]
pub struct AttributeValue(pub(super) Value);

macro_rules! values {
    ($($from:ty => $kind:ident),* $(,)?) => {$(
        impl From<$from> for AttributeValue {
            fn from(value: $from) -> Self {
                Self(Value::$kind(value.into()))
            }
        }
    )*};
}
values!(
    &str => Text, String => Text, &String => Text,
    i32 => Int, i64 => Int, u8 => Int, u16 => Int, u32 => Int,
    f32 => Real, f64 => Real,
    bool => Bool,
);

/// The attributes of a line, a measurement or a span: names and values.
pub type Attributes<'a> = &'a [(&'a str, AttributeValue)];

pub(super) fn list(attributes: Attributes<'_>) -> Vec<Attribute> {
    attributes
        .iter()
        .map(|(name, value)| Attribute {
            name: (*name).into(),
            value: value.0.clone(),
        })
        .collect()
}
