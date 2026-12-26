//! A plugin's `config.toml`, the settings that the admin gives it, which the
//! plugin reads through `host:settings/read` and adds keys to through
//! `host:settings/write`
//! ([ADR-0219](../../../docs/adr/ADR-0219-a-folder-for-each-plugin.md),
//! [ADR-0373](../../../docs/adr/ADR-0373-nested-settings-and-changes.md)).

use std::collections::BTreeMap;

use orewyn_shared::world::config::{ConfigNode, ConfigValue};
use toml::de::{DeTable, DeValue};

use crate::config::toml_error::{told, told_de};

/// Reads the values that `get` answers, each as text: a string as it is, a
/// number or a boolean as TOML writes it, a list as its items separated by
/// commas. Tables, and lists that hold lists or tables, have no text and are
/// read with [`plugin_tree`].
///
/// # Errors
///
/// Fails when the text is not TOML.
pub fn plugin_values(text: &str) -> Result<BTreeMap<String, String>, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| told_de(&e, text))?;
    Ok(table
        .into_iter()
        .filter_map(|(k, v)| Some((k, as_text(&v)?)))
        .collect())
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

/// The whole file as a tree, each value with its line.
///
/// # Errors
///
/// Fails when the text is not TOML, or a number does not fit.
pub fn plugin_tree(text: &str) -> Result<ConfigNode, String> {
    let table = DeTable::parse(text).map_err(|e| told_de(&e, text))?;
    let lines: Vec<usize> = text.match_indices('\n').map(|(at, _)| at).collect();
    Ok(ConfigNode {
        line: 1,
        value: table_of(table.into_inner(), &lines)?,
    })
}

fn line(lines: &[usize], at: usize) -> u32 {
    u32::try_from(lines.partition_point(|&end| end < at) + 1).unwrap_or(u32::MAX)
}

fn table_of(table: DeTable<'_>, lines: &[usize]) -> Result<ConfigValue, String> {
    let mut entries = table
        .into_iter()
        .map(|(key, value)| {
            let at = key.span().start;
            let node = ConfigNode {
                line: line(lines, at),
                value: {
                    let start = value.span().start;
                    value_of(value.into_inner(), start, lines)?
                },
            };
            Ok((at, key.into_inner().into_owned(), node))
        })
        .collect::<Result<Vec<_>, String>>()?;
    // As the admin wrote them, not by name.
    entries.sort_by_key(|(at, _, _)| *at);
    Ok(ConfigValue::Table(
        entries.into_iter().map(|(_, k, v)| (k, v)).collect(),
    ))
}

/// A number that does not fit, by its line: it can be a secret.
fn at_line(lines: &[usize], at: usize, why: &dyn std::fmt::Display) -> String {
    format!("line {}: {why}", line(lines, at))
}

fn value_of(value: DeValue<'_>, at: usize, lines: &[usize]) -> Result<ConfigValue, String> {
    Ok(match value {
        DeValue::String(s) => ConfigValue::Text(s.into_owned()),
        DeValue::Integer(n) => ConfigValue::Integer(
            i64::from_str_radix(n.as_str(), n.radix()).map_err(|e| at_line(lines, at, &e))?,
        ),
        DeValue::Float(f) => {
            ConfigValue::Float(f.as_str().parse().map_err(|e| at_line(lines, at, &e))?)
        }
        DeValue::Boolean(b) => ConfigValue::Bool(b),
        DeValue::Datetime(d) => ConfigValue::Text(d.to_string()),
        DeValue::Array(items) => ConfigValue::List(
            items
                .into_iter()
                .map(|item| {
                    let at = item.span().start;
                    Ok(ConfigNode {
                        line: line(lines, at),
                        value: value_of(item.into_inner(), at, lines)?,
                    })
                })
                .collect::<Result<_, String>>()?,
        ),
        DeValue::Table(table) => table_of(table, lines)?,
    })
}

/// The most bytes of a key that a plugin adds.
const MAX_KEY: usize = 256;
/// The most parts of such a key.
const MAX_PARTS: usize = 16;

/// `text` with `value`, written as TOML, at the dotted `key` when nothing is
/// there, under `comment`; `None` when the key is set. Everything that the
/// admin wrote stays, comments included.
///
/// # Errors
///
/// Fails when the text or the value is not TOML, the key is not one, or a part
/// of it is set to something that is not a table.
pub fn add_key(
    text: &str,
    key: &str,
    value: &str,
    comment: &str,
) -> Result<Option<String>, String> {
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| told(e.message(), e.span(), text))?;
    let value: toml_edit::Value = value.trim().parse().map_err(|e: toml_edit::TomlError| {
        let why = told(e.message(), e.span(), value.trim());
        format!("the value of `{key}` is not TOML: {why}")
    })?;
    let parts: Vec<&str> = key.split('.').collect();
    let Some((last, tables)) = parts.split_last() else {
        return Err("an empty key".to_owned());
    };
    // A table for each part, written one inside another: a long key would
    // overflow the stack and write a header for each part.
    if key.len() > MAX_KEY || parts.len() > MAX_PARTS || parts.iter().any(|p| p.is_empty()) {
        return Err(format!(
            "a key is at most {MAX_PARTS} parts joined by `.`, {MAX_KEY} bytes in all"
        ));
    }
    let mut table: &mut dyn toml_edit::TableLike = doc.as_table_mut();
    for part in tables {
        table = table
            .entry(part)
            .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()))
            .as_table_like_mut()
            .ok_or_else(|| format!("`{part}` of `{key}` is not a table"))?;
    }
    if table.contains_key(last) {
        return Ok(None);
    }
    table.insert(last, toml_edit::Item::Value(value));
    // An inline table holds no comments.
    let decor = table.key_mut(last);
    if let (Some(mut name), false) = (decor, comment.is_empty()) {
        let mut lines = String::new();
        for line in comment.lines() {
            let line = line.replace(|c: char| c.is_control(), " ");
            lines.extend(["# ", &line, "\n"]);
        }
        name.leaf_decor_mut().set_prefix(lines);
    }
    Ok(Some(doc.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_settings_are_read_as_text_and_tables_are_left_to_the_tree() {
        let got = plugin_values(
            "max-speed = 0.7\nalerts = true\nworlds = [\"a\", \"b\"]\nname = \"x\"\n[deep]\nx = 1",
        );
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
    }

    #[test]
    fn the_tree_has_every_value_with_its_line() {
        let tree = plugin_tree("# kits\nb = 0x10\n\n[kits.pvp]\nitems = [\n  \"sword\",\n]\n");
        let Ok(tree) = tree else { panic!("{tree:?}") };
        let at = |path| tree.get(path).map(|n| (n.line, n.value.clone()));
        assert_eq!(at("b"), Some((2, ConfigValue::Integer(16))));
        assert_eq!(
            at("kits.pvp.items.0"),
            Some((6, ConfigValue::Text("sword".to_owned())))
        );
        assert_eq!(tree.entries().first().map(|(k, _)| k.as_str()), Some("b"));
    }

    #[test]
    fn a_key_is_added_once_and_the_comments_stay() {
        let text = "# mine\nspeed = 2 # fast\n";
        let added = add_key(text, "arena.size", "8", "Players in an arena.");
        assert_eq!(
            added,
            Ok(Some(
                "# mine\nspeed = 2 # fast\n\n[arena]\n# Players in an arena.\nsize = 8\n"
                    .to_owned()
            ))
        );
        assert_eq!(add_key(text, "speed", "9", ""), Ok(None));
        assert!(add_key(text, "speed.x", "9", "").is_err());
        assert!(add_key(text, &"a.".repeat(100), "1", "").is_err());
        assert!(add_key(text, "a", "not toml", "").is_err());
    }
}
