//! A plugin's `config.toml`, the settings that the admin gives it, which the
//! plugin reads through `host:settings/read`
//! ([ADR 0480](../../../docs/adr/0480-a-folder-for-each-plugin.md)).

use std::collections::BTreeMap;

/// Reads the file, with each value as text: a string as it is, a number or a
/// boolean as TOML writes it, a list as its items separated by commas.
///
/// # Errors
///
/// Fails when the text is not TOML, or a value is a table.
pub fn plugin_values(text: &str) -> Result<BTreeMap<String, String>, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    table
        .into_iter()
        .map(|(k, v)| match as_text(&v) {
            Some(t) => Ok((k, t)),
            None => Err(format!(
                "{k}: a setting is a string, number, boolean or list of them"
            )),
        })
        .collect()
}

fn as_text(v: &toml::Value) -> Option<String> {
    match v {
        toml::Value::String(s) => Some(s.clone()),
        toml::Value::Integer(n) => Some(n.to_string()),
        toml::Value::Float(f) => Some(f.to_string()),
        toml::Value::Boolean(b) => Some(b.to_string()),
        toml::Value::Array(items) => items
            .iter()
            .map(|i| match i {
                toml::Value::Array(_) => None,
                _ => as_text(i),
            })
            .collect::<Option<Vec<_>>>()
            .map(|t| t.join(",")),
        toml::Value::Datetime(d) => Some(d.to_string()),
        toml::Value::Table(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_read_as_text_and_nested_tables_are_refused() {
        let got =
            plugin_values("max-speed = 0.7\nalerts = true\nworlds = [\"a\", \"b\"]\nname = \"x\"");
        let want: BTreeMap<String, String> = [
            ("alerts", "true"),
            ("max-speed", "0.7"),
            ("name", "x"),
            ("worlds", "a,b"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        assert_eq!(got, Ok(want));
        assert!(plugin_values("[deep]\nx = 1").is_err());
    }
}
