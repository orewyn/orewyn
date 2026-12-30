//! A TOML value written as JSON, which YAML 1.2 reads the same.

use toml_edit::Value;

/// A string in double quotes.
pub(in super::super) fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// `value` on one line; a date is text.
///
/// # Errors
///
/// Fails for `inf` and `nan`, which JSON does not have.
pub(super) fn json(value: &Value) -> Result<String, String> {
    Ok(match value {
        Value::String(s) => quoted(s.value()),
        Value::Integer(n) => n.value().to_string(),
        Value::Float(f) => serde_json::Number::from_f64(*f.value())
            .ok_or("`inf` and `nan` are added to TOML files only")?
            .to_string(),
        Value::Boolean(b) => b.value().to_string(),
        Value::Datetime(d) => quoted(&d.value().to_string()),
        Value::Array(items) => {
            let items = items.iter().map(json).collect::<Result<Vec<_>, _>>()?;
            format!("[{}]", items.join(", "))
        }
        Value::InlineTable(table) => {
            let entries = table
                .iter()
                .map(|(k, v)| Ok(format!("{}: {}", quoted(k), json(v)?)))
                .collect::<Result<Vec<_>, String>>()?;
            format!("{{{}}}", entries.join(", "))
        }
    })
}
