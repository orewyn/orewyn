//! A vanilla `server.properties` as the text of an Orewyn config
//! ([ADR-0336](../../../../docs/adr/ADR-0336-import-the-settings-of-a-vanilla-server.md)).

mod features;
mod properties;
mod rules;
#[cfg(test)]
mod tests;
mod worlds;

use std::collections::BTreeMap;
use std::path::Path;

use toml::{Table, Value};

use crate::config::{CONFIG_VERSION, Config, ConfigError};

/// A config made from a vanilla server.
#[derive(Debug)]
pub struct Imported {
    /// The text of the config file.
    pub config: String,
    /// The properties that the config does not carry over, each with why, in
    /// the order of their names.
    pub not_carried: Vec<(String, String)>,
}

/// Turns the text of `server.properties` into a config. `server` is the folder
/// of the vanilla server, which the config names for its world.
///
/// # Errors
///
/// The values that were carried over do not make a config that starts.
pub fn import(server: &Path, text: &str) -> Result<Imported, ConfigError> {
    let mut draft = Draft {
        rest: properties::parse(text),
        out: Table::new(),
        notes: BTreeMap::new(),
    };
    draft.set(&["config-version"], i64::from(CONFIG_VERSION));
    worlds::apply(&mut draft, server);
    features::apply(&mut draft, server);
    rules::apply(&mut draft);
    let body = toml::to_string(&draft.out).unwrap_or_default();
    Config::from_toml(&body)?;
    let config = format!(
        "# Imported from a vanilla server by `orewyn import`.\n\
         # A key that is not here keeps its default.\n\n{body}"
    );
    Ok(Imported {
        config,
        not_carried: draft.notes.into_iter().collect(),
    })
}

/// Whether the text of an `eula.txt` says `eula=true`, read as vanilla reads it.
#[must_use]
pub fn eula_accepted(text: &str) -> bool {
    properties::parse(text)
        .get("eula")
        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

/// The config being written, and the properties not yet looked at.
struct Draft {
    rest: BTreeMap<String, String>,
    out: Table,
    notes: BTreeMap<String, String>,
}

impl Draft {
    /// Takes a property; `None` when it is absent or empty, which carries nothing.
    fn take(&mut self, name: &str) -> Option<String> {
        self.rest.remove(name).filter(|v| !v.is_empty())
    }

    fn note(&mut self, name: &str, why: impl Into<String>) {
        self.notes.insert(name.to_owned(), why.into());
    }

    fn set(&mut self, path: &[&str], value: impl Into<Value>) {
        set(&mut self.out, path, value.into());
    }

    fn flag(&mut self, name: &str) -> Option<bool> {
        let text = self.take(name)?;
        let flag = text.parse().ok();
        if flag.is_none() {
            self.note(name, format!("`{text}` is not `true` or `false`"));
        }
        flag
    }

    /// A whole number in `range`.
    fn number(&mut self, name: &str, range: std::ops::RangeInclusive<i64>) -> Option<i64> {
        let text = self.take(name)?;
        let number = text.parse().ok().filter(|n| range.contains(n));
        if number.is_none() {
            self.note(
                name,
                format!(
                    "`{text}` is not a number from {} to {}",
                    range.start(),
                    range.end()
                ),
            );
        }
        number
    }
}

fn set(table: &mut Table, path: &[&str], value: Value) {
    match path {
        [] => {}
        [key] => {
            table.insert((*key).to_owned(), value);
        }
        [head, tail @ ..] => {
            let child = table
                .entry(*head)
                .or_insert_with(|| Value::Table(Table::new()));
            if let Value::Table(child) = child {
                set(child, tail, value);
            }
        }
    }
}
