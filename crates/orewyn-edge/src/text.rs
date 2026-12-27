//! Text components as JSON, for disconnect reasons.

use crate::edge::states::world::node;
use crate::model::Text;
use crate::protocol::Nbt;
use serde_json::{Value, json};

/// A plain text component.
pub(crate) fn plain(text: &str) -> Value {
    json!({ "text": text })
}

/// A translated component, which the client shows in its own language.
pub(crate) fn translate(key: &str, with: &[&str]) -> Value {
    if with.is_empty() {
        json!({ "translate": key })
    } else {
        json!({ "translate": key, "with": with })
    }
}

/// A neutral text component as the JSON that the client reads. It has the
/// keys of the network form, so clicks, hovers and the other parts are alike.
pub(crate) fn component(text: &Text) -> Value {
    node(text).map_or_else(|_| plain(&text.to_plain()), json_of)
}

/// The network form as JSON. Its only bytes are the style flags.
fn json_of(nbt: Nbt) -> Value {
    match nbt {
        Nbt::String(s) => Value::String(s),
        Nbt::Byte(b) => Value::Bool(b != 0),
        Nbt::Int(i) => i.into(),
        Nbt::List(list) => list.into_items().into_iter().map(json_of).collect(),
        Nbt::Compound(c) => Value::Object(
            c.into_entries()
                .map(|(key, value)| (key, json_of(value)))
                .collect(),
        ),
        _ => Value::Null,
    }
}
