//! The keys that a plugin adds to a TOML, JSON or YAML file of its folder
//! ([ADR-2817](../../../../docs/adr/ADR-2817-plugins-add-keys-to-json-and-yaml.md)).
//! The value is TOML for each format.

use orewyn_shared::world::config::{ConfigNode, ConfigValue};
use orewyn_shared::world::db::encode;

use super::{Format, json, plugin_tree, yaml};
pub(super) use render::quoted;

mod render;
#[cfg(test)]
mod tests;
mod toml_file;

/// The most bytes of a key that a plugin adds.
const MAX_KEY: usize = 256;
/// The most parts of such a key.
const MAX_PARTS: usize = 16;

/// The key to add and what goes with it.
pub(super) struct Added<'a> {
    pub(super) key: &'a str,
    pub(super) parts: Vec<&'a str>,
    pub(super) value: toml_edit::Value,
    pub(super) comment: &'a str,
}

/// `text`, the file at `path`, with `value`, written as TOML, at the dotted
/// `key` when nothing is there, under `comment` where the format has comments;
/// `None` when the key is set. Everything that the admin wrote stays.
///
/// # Errors
///
/// Fails when the text is not of its format, the value is not TOML, the key is
/// not one, a part of it is set to something that is not a table, or the key
/// cannot be added without changing what is there.
pub fn add_key(
    path: &str,
    text: &str,
    key: &str,
    value: &str,
    comment: &str,
) -> Result<Option<String>, String> {
    let value: toml_edit::Value = value.trim().parse().map_err(|e: toml_edit::TomlError| {
        let why = crate::toml_error::told(e.message(), e.span(), value.trim());
        format!("the value of `{key}` is not TOML: {why}")
    })?;
    let parts: Vec<&str> = key.split('.').collect();
    // A table for each part, written one inside another: a long key would
    // overflow the stack and write a header for each part.
    if key.len() > MAX_KEY || parts.len() > MAX_PARTS || parts.iter().any(|p| p.is_empty()) {
        return Err(format!(
            "a key is at most {MAX_PARTS} parts joined by `.`, {MAX_KEY} bytes in all"
        ));
    }
    let added = Added {
        key,
        parts,
        value,
        comment,
    };
    match Format::of(path) {
        Format::Toml => toml_file::add(text, added),
        format => add_as_text(path, format, text, &added),
    }
}

/// Adds lines to a JSON or YAML file, then reads it again: the file must hold
/// what it held and the new key, and nothing else.
fn add_as_text(
    path: &str,
    format: Format,
    text: &str,
    added: &Added<'_>,
) -> Result<Option<String>, String> {
    // A file that is not there.
    let text = match format {
        Format::Json if text.is_empty() => "{}\n",
        _ => text,
    };
    let mut want = plugin_tree(path, text)?;
    if is_set(&want, added)? {
        return Ok(None);
    }
    let value = render::json(&added.value)?;
    let new = match format {
        Format::Json => json::add::insert(text, added, &value)?,
        _ => yaml::add::insert(text, added, &value)?,
    };
    let read = json::tree(&format!("{{\"value\": {value}}}"))?;
    let read = read.get("value").cloned();
    put(&mut want, &added.parts, read.ok_or("the value is not set")?);
    let got = plugin_tree(path, &new).ok().map(|tree| content(&tree));
    if got != Some(content(&want)) {
        return Err(format!(
            "`{}` cannot be added without changing what the file holds",
            added.key
        ));
    }
    Ok(Some(new))
}

/// Whether the key is in the tree.
fn is_set(tree: &ConfigNode, added: &Added<'_>) -> Result<bool, String> {
    let mut node = tree;
    for part in &added.parts {
        let ConfigValue::Table(entries) = &node.value else {
            return Err(format!("a part of `{}` is not a table", added.key));
        };
        match entries.iter().find(|(k, _)| k == part) {
            Some((_, next)) => node = next,
            None => return Ok(false),
        }
    }
    Ok(true)
}

/// Puts `value` at `parts`, after what each table holds.
fn put(node: &mut ConfigNode, parts: &[&str], value: ConfigNode) {
    let (ConfigValue::Table(entries), Some((first, rest))) = (&mut node.value, parts.split_first())
    else {
        return;
    };
    if rest.is_empty() {
        entries.push(((*first).to_owned(), value));
        return;
    }
    let at = entries.iter().position(|(k, _)| k == first);
    let at = at.unwrap_or_else(|| {
        let empty = ConfigNode {
            line: 0,
            value: ConfigValue::Table(Vec::new()),
        };
        entries.push(((*first).to_owned(), empty));
        entries.len() - 1
    });
    if let Some((_, table)) = entries.get_mut(at) {
        put(table, rest, value);
    }
}

/// The tree without its lines, as bytes: a `.nan` of the file equals itself.
fn content(tree: &ConfigNode) -> Vec<u8> {
    fn strip(node: &ConfigNode) -> ConfigNode {
        let value = match &node.value {
            ConfigValue::List(items) => ConfigValue::List(items.iter().map(strip).collect()),
            ConfigValue::Table(entries) => {
                ConfigValue::Table(entries.iter().map(|(k, v)| (k.clone(), strip(v))).collect())
            }
            value => value.clone(),
        };
        ConfigNode { line: 0, value }
    }
    encode(&strip(tree))
}

/// The lines of a comment, with no character that would end one early.
pub(super) fn comment_lines(comment: &str) -> impl Iterator<Item = String> {
    comment.lines().map(|line| {
        line.replace(
            |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'),
            " ",
        )
    })
}
