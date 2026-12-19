//! Text components as JSON, for disconnect reasons.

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
