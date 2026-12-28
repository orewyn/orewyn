//! What a client can be shown of an added advancement. What it cannot read disconnects
//! it, so only what is surely right is let through.

use serde_json::Value;

use crate::model::TEAM_COLORS;
use crate::model::item::ItemData;
use crate::vanilla::progress::Id;
use crate::vanilla::progress::catalogue::Source;

/// The longest identifier or criterion name, in bytes.
const MAX_NAME: usize = 256;
/// The longest string in a title or description, in bytes.
const MAX_TEXT: usize = 4096;

/// Whether `name` is short enough to send.
fn short(name: &str) -> bool {
    name.len() <= MAX_NAME
}

/// Whether the advancement `value` of a plugin or a data pack can be loaded: a client can
/// read it, and every condition can be checked.
pub(super) fn readable(
    source: &Source,
    items: &ItemData,
    id: &Id,
    value: &Value,
) -> Result<(), String> {
    if !short(id.as_str()) {
        return Err("the name is too long".to_owned());
    }
    source.check(id, value).map_err(|e| e.to_string())?;
    shown(value, items).map_err(|why| format!("{id}: {why}"))
}

/// Checks the criterion names, the icon and the texts of an advancement.
fn shown(value: &Value, items: &ItemData) -> Result<(), &'static str> {
    let criteria = value.get("criteria").and_then(Value::as_object);
    if !criteria.into_iter().flatten().all(|(name, _)| short(name)) {
        return Err("a criterion name is too long");
    }
    let Some(display) = value.get("display") else {
        return Ok(());
    };
    let icon = display.pointer("/icon/id").and_then(Value::as_str);
    let kind = icon.and_then(|i| items.table.get(i));
    let kind = kind.filter(|k| k.name != "minecraft:air");
    let kind = kind.ok_or("the icon is not an item")?;
    let count = display.pointer("/icon/count");
    let fits = |n: &Value| {
        n.as_u64()
            .is_some_and(|n| (1..=u64::from(kind.max_stack)).contains(&n))
    };
    if !count.is_none_or(fits) {
        return Err("the icon's count does not fit in a stack");
    }
    if !display.get("title").is_some_and(text) {
        return Err("`title` is not a text component that orewyn sends");
    }
    if !display.get("description").is_some_and(text) {
        return Err("`description` is not a text component that orewyn sends");
    }
    Ok(())
}

/// A string, a text or translation with its style, or a list of these.
fn text(value: &Value) -> bool {
    match value {
        Value::String(s) => s.len() <= MAX_TEXT,
        Value::Array(parts) => !parts.is_empty() && parts.iter().all(text),
        Value::Object(map) => {
            (map.contains_key("text") || map.contains_key("translate"))
                && map.iter().all(|(key, v)| part(key, v))
        }
        _ => false,
    }
}

fn part(key: &str, value: &Value) -> bool {
    let string = value.as_str().filter(|s| s.len() <= MAX_TEXT);
    match key {
        "text" | "translate" | "fallback" => string.is_some(),
        "color" => string.is_some_and(color),
        "bold" | "italic" | "underlined" | "strikethrough" | "obfuscated" => value.is_boolean(),
        "extra" => value.is_array() && text(value),
        "with" => value
            .as_array()
            .is_some_and(|a| a.iter().all(|v| v.is_number() || text(v))),
        _ => false,
    }
}

fn color(name: &str) -> bool {
    let hex = name.strip_prefix('#');
    TEAM_COLORS.contains(&name)
        || hex.is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::text;

    #[test]
    fn only_what_a_client_reads_is_a_text() {
        let good = [
            json!("A stick"),
            json!({"translate": "a.b", "with": [1, "x"], "color": "#00ff00", "bold": true}),
            json!([{"text": "a", "extra": [{"text": "b", "color": "red"}]}]),
        ];
        let bad = [
            json!({}),
            json!([]),
            json!([1, 2]),
            json!({"foo": 1}),
            json!({"text": "a", "color": "reddish"}),
            json!({"text": "a", "extra": []}),
            json!("x".repeat(5000)),
        ];
        assert!(good.iter().all(text));
        assert!(!bad.iter().any(text), "{bad:?}");
    }
}
