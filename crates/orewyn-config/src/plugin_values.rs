//! `[plugins."<id>".settings]`: the settings that the admin gives a plugin,
//! which the plugin reads through `host:settings/read`
//! ([ADR 0116](../../../docs/adr/0116-plugin-settings.md)).

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};

/// Reads the table, with each value as text: a string as it is, a number
/// or a boolean as TOML writes it, a list as its items separated by commas.
/// A nested table is refused.
pub(crate) fn as_text<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, String>, D::Error> {
    let table = toml::Table::deserialize(d)?;
    table
        .into_iter()
        .map(|(k, v)| {
            text(&v).map(|t| (k.clone(), t)).ok_or_else(|| {
                serde::de::Error::custom(format!(
                    "settings.{k}: a setting is a string, number, boolean or list of them"
                ))
            })
        })
        .collect()
}

fn text(v: &toml::Value) -> Option<String> {
    match v {
        toml::Value::String(s) => Some(s.clone()),
        toml::Value::Integer(n) => Some(n.to_string()),
        toml::Value::Float(f) => Some(f.to_string()),
        toml::Value::Boolean(b) => Some(b.to_string()),
        toml::Value::Array(items) => items
            .iter()
            .map(|i| {
                if matches!(i, toml::Value::Array(_)) {
                    None
                } else {
                    text(i)
                }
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

    #[derive(Deserialize)]
    struct T {
        #[serde(deserialize_with = "as_text")]
        settings: BTreeMap<String, String>,
    }

    #[test]
    fn settings_are_read_as_text_and_nested_tables_are_refused() {
        let t: T = toml::from_str(
            "[settings]\nmax-speed = 0.7\nalerts = true\nworlds = [\"a\", \"b\"]\nname = \"x\"",
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let want: BTreeMap<String, String> = [
            ("alerts", "true"),
            ("max-speed", "0.7"),
            ("name", "x"),
            ("worlds", "a,b"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        assert_eq!(t.settings, want);
        assert!(toml::from_str::<T>("[settings.deep]\nx = 1").is_err());
    }
}
