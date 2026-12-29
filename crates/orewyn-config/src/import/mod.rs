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
    let mut draft = Draft::new(text, Table::new());
    let version = Value::from(i64::from(CONFIG_VERSION));
    set(&mut draft.out, &["config-version"], version);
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

/// The keys that the text of `server.properties` gives an instance that starts
/// with the keys of `held`, its config file. It gives no world.
pub(crate) fn overlay(server: &Path, text: &str, held: Table) -> Overlay {
    let mut draft = Draft::new(text, held);
    worlds::skip(&mut draft);
    features::apply(&mut draft, server);
    rules::apply(&mut draft);
    Overlay {
        held: draft.held,
        out: draft.out,
        sets: draft.sets,
        notes: draft.notes.into_iter().collect(),
    }
}

/// What a start takes from `server.properties`, not yet joined with the config.
pub(crate) struct Overlay {
    /// The keys of the config file.
    pub held: Table,
    /// The keys that the properties give.
    pub out: Table,
    /// Each key of `out`, with the property that gave it.
    pub sets: Vec<(Vec<&'static str>, &'static str)>,
    /// The properties that are not applied, or applied with a change.
    pub notes: Vec<(String, String)>,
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
    sets: Vec<(Vec<&'static str>, &'static str)>,
    /// The keys that the config file of a start has; none for an import.
    held: Table,
    notes: BTreeMap<String, String>,
}

impl Draft {
    fn new(text: &str, held: Table) -> Self {
        Self {
            rest: properties::parse(text),
            out: Table::new(),
            sets: Vec::new(),
            held,
            notes: BTreeMap::new(),
        }
    }

    /// Whether the config file of a start has this key.
    fn holds(&self, path: &[&str]) -> bool {
        get(&self.held, path).is_some()
    }

    /// Whether the config file of a start turns this on.
    fn holds_on(&self, path: &[&str]) -> bool {
        get(&self.held, path).and_then(Value::as_bool) == Some(true)
    }

    /// Takes a property; `None` when it is absent or empty, which carries nothing.
    fn take(&mut self, name: &str) -> Option<String> {
        self.rest.remove(name).filter(|v| !v.is_empty())
    }

    fn note(&mut self, name: &str, why: impl Into<String>) {
        self.notes.insert(name.to_owned(), why.into());
    }

    fn set(&mut self, property: &'static str, path: &[&'static str], value: impl Into<Value>) {
        set(&mut self.out, path, value.into());
        self.sets.push((path.to_vec(), property));
    }

    fn flag(&mut self, name: &str) -> Option<bool> {
        let text = self.take(name)?;
        let flag = text.parse().ok();
        if flag.is_none() {
            self.note(name, "the value is not `true` or `false`");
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
                    "the value is not a number from {} to {}",
                    range.start(),
                    range.end()
                ),
            );
        }
        number
    }
}

/// The value of a key, by its path.
pub(crate) fn get<'a>(table: &'a Table, path: &[&str]) -> Option<&'a Value> {
    let (head, tail) = path.split_first()?;
    let value = table.get(*head)?;
    if tail.is_empty() {
        Some(value)
    } else {
        get(value.as_table()?, tail)
    }
}

pub(crate) fn set(table: &mut Table, path: &[&str], value: Value) {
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
