//! A plugin's settings file, `config.toml`, `config.json`, `config.yml` or
//! `config.yaml`, that the admin writes and the plugin reads through
//! `host:settings/read`, and the keys that it adds through `host:settings/write`
//! ([ADR-0219](../../../docs/adr/ADR-0219-a-folder-for-each-plugin.md),
//! [ADR-0373](../../../docs/adr/ADR-0373-nested-settings-and-changes.md),
//! [ADR-2814](../../../docs/adr/ADR-2814-plugin-settings-can-be-json.md),
//! [ADR-2816](../../../docs/adr/ADR-2816-plugin-settings-can-be-yaml.md),
//! [ADR-2817](../../../docs/adr/ADR-2817-plugins-add-keys-to-json-and-yaml.md)).
//!
//! The extension of a file picks its reader, here and nowhere else: another
//! format is a [`Format`], its reader and its name in [`SETTINGS_FILES`].

use std::collections::BTreeMap;
use std::path::Path;

use orewyn_shared::world::config::{ConfigNode, ConfigValue};

mod add;
mod json;
mod toml_tree;
mod yaml;

pub use add::add_key;

/// The names of the file that holds a plugin's settings. A folder has at most one.
pub const SETTINGS_FILES: [&str; 4] = ["config.toml", "config.json", "config.yml", "config.yaml"];

#[derive(Clone, Copy)]
enum Format {
    Toml,
    Json,
    Yaml,
}

impl Format {
    /// JSON or YAML by its extension; any other file is read as TOML.
    fn of(path: &str) -> Self {
        match Path::new(path).extension() {
            Some(e) if e == "json" => Self::Json,
            Some(e) if e == "yml" || e == "yaml" => Self::Yaml,
            _ => Self::Toml,
        }
    }
}

/// The settings file of a folder, when it has one. `has` says whether a file is there.
///
/// # Errors
///
/// Fails when the folder has more than one, and names them.
pub fn settings_file(has: impl Fn(&str) -> bool) -> Result<Option<&'static str>, String> {
    let there: Vec<&str> = SETTINGS_FILES
        .into_iter()
        .filter(|name| has(name))
        .collect();
    match there.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one)),
        [rest @ .., last] => Err(format!(
            "the folder has {} and {last}; keep one of them",
            rest.join(", ")
        )),
    }
}

/// The whole file as a tree, each value with its line. `path` names the format.
///
/// # Errors
///
/// Fails when the text is not of its format, or a number does not fit.
pub fn plugin_tree(path: &str, text: &str) -> Result<ConfigNode, String> {
    match Format::of(path) {
        Format::Toml => toml_tree::tree(text),
        Format::Json => json::tree(text),
        Format::Yaml => yaml::tree(text),
    }
}

/// The values that `get` answers, each as text: a string as it is, a number or
/// a boolean as TOML writes it, a list as its items separated by commas.
/// Tables, and lists that hold lists or tables, have no text and are read with
/// [`plugin_tree`].
///
/// # Errors
///
/// Fails as [`plugin_tree`] does.
pub fn plugin_values(path: &str, text: &str) -> Result<BTreeMap<String, String>, String> {
    Ok(plugin_tree(path, text)?
        .entries()
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), as_text(v)?)))
        .collect())
}

fn as_text(node: &ConfigNode) -> Option<String> {
    match &node.value {
        ConfigValue::Text(s) => Some(s.clone()),
        ConfigValue::Integer(n) => Some(n.to_string()),
        ConfigValue::Float(f) => Some(f.to_string()),
        ConfigValue::Bool(b) => Some(b.to_string()),
        ConfigValue::List(items) => items
            .iter()
            .map(|i| match i.value {
                ConfigValue::List(_) => None,
                _ => as_text(i),
            })
            .collect::<Option<Vec<_>>>()
            .map(|t| t.join(",")),
        ConfigValue::Table(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn flat_settings_are_read_as_text_and_tables_are_left_to_the_tree() {
        let toml =
            "max-speed = 0.7\nalerts = true\nworlds = [\"a\", \"b\"]\nname = \"x\"\n[deep]\nx = 1";
        let json = r#"{"max-speed": 0.7, "alerts": true, "worlds": ["a", "b"], "name": "x",
            "deep": {"x": 1}, "unset": null}"#;
        let want = map(&[
            ("alerts", "true"),
            ("max-speed", "0.7"),
            ("name", "x"),
            ("worlds", "a,b"),
        ]);
        assert_eq!(plugin_values("config.toml", toml), Ok(want.clone()));
        assert_eq!(plugin_values("config.json", json), Ok(want.clone()));
        let yaml = "max-speed: 0.7\nalerts: true\nworlds: [a, b]\nname: x\ndeep: {x: 1}\nunset:\n";
        assert_eq!(plugin_values("config.yml", yaml), Ok(want.clone()));
        assert_eq!(plugin_values("config.yaml", yaml), Ok(want));
    }

    #[test]
    fn a_folder_has_one_settings_file() {
        assert_eq!(settings_file(|_| false), Ok(None));
        assert_eq!(
            settings_file(|n| n == "config.json"),
            Ok(Some("config.json"))
        );
        let both = settings_file(|n| n != "config.json" && n != "config.toml");
        assert_eq!(
            both,
            Err("the folder has config.yml and config.yaml; keep one of them".to_owned())
        );
        let all = settings_file(|_| true).unwrap_err();
        assert!(
            SETTINGS_FILES.iter().all(|name| all.contains(name)),
            "{all}"
        );
    }

    #[test]
    fn the_tree_has_every_value_with_its_line() {
        let toml = "# kits\nb = 0x10\n\n[kits.pvp]\nitems = [\n  \"sword\",\n]\n";
        let json = "{\n\"b\": 16,\n\n\"kits\": {\"pvp\": {\"items\": [\n  \"sword\"\n]}}}";
        let yaml = "# kits\nb: 0x10\n\nkits:\n  pvp:\n    items:\n      - sword\n";
        for (path, text, line) in [("a.toml", toml, 6), ("a.json", json, 5), ("a.yml", yaml, 7)] {
            let tree = plugin_tree(path, text);
            let Ok(tree) = tree else { panic!("{tree:?}") };
            let at = |path| tree.get(path).map(|n| (n.line, n.value.clone()));
            assert_eq!(at("b"), Some((2, ConfigValue::Integer(16))));
            assert_eq!(
                at("kits.pvp.items.0"),
                Some((line, ConfigValue::Text("sword".to_owned())))
            );
            assert_eq!(tree.entries().first().map(|(k, _)| k.as_str()), Some("b"));
        }
    }
}
