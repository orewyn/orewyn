//! Text components as JSON, for disconnect reasons.

use crate::model::{Style, Text};
use serde_json::{Map, Value, json};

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

/// A neutral text component as the JSON that the client reads. One
/// unstyled span is a plain object; more spans go in `extra`.
pub(crate) fn component(text: &Text) -> Value {
    match text.spans.as_slice() {
        [one] => Value::Object(span(one)),
        spans => {
            let extra: Vec<Value> = spans.iter().map(|s| Value::Object(span(s))).collect();
            json!({ "text": "", "extra": extra })
        }
    }
}

fn span(s: &crate::model::Span) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("text".to_owned(), Value::String(s.text.clone()));
    if let Some(color) = &s.color {
        map.insert("color".to_owned(), Value::String(color.clone()));
    }
    let flags = [
        ("bold", Style::BOLD),
        ("italic", Style::ITALIC),
        ("underlined", Style::UNDERLINED),
        ("strikethrough", Style::STRIKETHROUGH),
        ("obfuscated", Style::OBFUSCATED),
    ];
    for (name, bit) in flags {
        if s.style.has(bit) {
            map.insert(name.to_owned(), Value::Bool(true));
        }
    }
    map
}
