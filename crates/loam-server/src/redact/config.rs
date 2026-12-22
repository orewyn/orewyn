//! Redacting the config file.

use super::{SECRET, secret_name, text};

/// The config file with secrets, plugin settings, URL credentials and
/// addresses hidden. A file that does not parse is left out whole.
#[must_use]
pub fn config(toml_text: &str) -> String {
    let Ok(mut table) = toml_text.parse::<toml::Table>() else {
        return "# the config does not parse, so it is left out".to_owned();
    };
    for (key, value) in &mut table {
        hide(key, value);
    }
    toml::to_string(&table).unwrap_or_else(|_| "# the config cannot be written".to_owned())
}

fn hide(key: &str, value: &mut toml::Value) {
    if secret_name(key) {
        *value = SECRET.into();
        return;
    }
    match value {
        toml::Value::String(s) => *s = text(&url(s)),
        toml::Value::Array(items) => items.iter_mut().for_each(|v| hide(key, v)),
        toml::Value::Table(t) => {
            for (k, v) in t.iter_mut() {
                match v {
                    // A plugin setting can be a secret under any name.
                    toml::Value::Table(s) if k == "settings" => {
                        for (_, setting) in s.iter_mut() {
                            *setting = SECRET.into();
                        }
                    }
                    _ => hide(k, v),
                }
            }
        }
        _ => {}
    }
}

/// A URL without its user, password and query.
fn url(value: &str) -> String {
    let Some((scheme, rest)) = value.split_once("://") else {
        return value.to_owned();
    };
    let (rest, query) = rest.split_once('?').map_or((rest, ""), |(r, q)| (r, q));
    let (authority, path) = rest.find('/').map_or((rest, ""), |i| rest.split_at(i));
    let authority = authority.rsplit_once('@').map_or_else(
        || authority.to_owned(),
        |(_, host)| format!("{SECRET}@{host}"),
    );
    let query = if query.is_empty() {
        String::new()
    } else {
        format!("?{SECRET}")
    };
    format!("{scheme}://{authority}{path}{query}")
}
