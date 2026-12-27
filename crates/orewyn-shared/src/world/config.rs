//! A plugin's settings file as a tree, as it travels from the host to a plugin
//! ([ADR-0373](../../../../docs/adr/ADR-0373-nested-settings-and-changes.md)).

use alloc::string::String;
use alloc::vec::Vec;

use super::db::Wire;

/// A value of a settings file and the line where it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigNode {
    /// The line in the file, from 1.
    pub line: u32,
    /// The value.
    pub value: ConfigValue,
}

/// A TOML value. A date or time is its text.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    /// A string, date or time.
    Text(String),
    /// An integer.
    Integer(i64),
    /// A float.
    Float(f64),
    /// A boolean.
    Bool(bool),
    /// A list.
    List(Vec<ConfigNode>),
    /// A table, with its keys in order.
    Table(Vec<(String, ConfigNode)>),
}

impl ConfigNode {
    /// The node at a dotted path such as `kits.pvp.items`. A part that is a
    /// number picks an item of a list.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Self> {
        path.split('.')
            .try_fold(self, |node, part| match &node.value {
                ConfigValue::Table(entries) => {
                    entries.iter().find(|(k, _)| k == part).map(|(_, v)| v)
                }
                ConfigValue::List(items) => items.get(part.parse::<usize>().ok()?),
                _ => None,
            })
    }

    /// Calls `each` with every string and the key that it sits under.
    pub fn strings(&self, key: &str, each: &mut dyn FnMut(&str, &str)) {
        if let Some(text) = self.as_str() {
            each(key, text);
        }
        for (name, child) in self.entries() {
            child.strings(name, each);
        }
        for item in self.items() {
            item.strings(key, each);
        }
    }

    /// The text of a string.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match &self.value {
            ConfigValue::Text(t) => Some(t),
            _ => None,
        }
    }

    /// The integer.
    #[must_use]
    pub const fn as_integer(&self) -> Option<i64> {
        match self.value {
            ConfigValue::Integer(n) => Some(n),
            _ => None,
        }
    }

    /// The float. An integer is not one.
    #[must_use]
    pub const fn as_float(&self) -> Option<f64> {
        match self.value {
            ConfigValue::Float(n) => Some(n),
            _ => None,
        }
    }

    /// The boolean.
    #[must_use]
    pub const fn as_bool(&self) -> Option<bool> {
        match self.value {
            ConfigValue::Bool(b) => Some(b),
            _ => None,
        }
    }

    /// The items of a list. The result is empty for anything else.
    #[must_use]
    pub fn items(&self) -> &[Self] {
        match &self.value {
            ConfigValue::List(items) => items,
            _ => &[],
        }
    }

    /// The entries of a table. The result is empty for anything else.
    #[must_use]
    pub fn entries(&self) -> &[(String, Self)] {
        match &self.value {
            ConfigValue::Table(entries) => entries,
            _ => &[],
        }
    }
}

/// The deepest tree that decodes: the parser of the host stops before it.
const MAX_DEPTH: u32 = 100;

impl Wire for ConfigNode {
    fn put(&self, out: &mut Vec<u8>) {
        self.line.put(out);
        match &self.value {
            ConfigValue::Text(v) => {
                out.push(0);
                v.put(out);
            }
            ConfigValue::Integer(v) => {
                out.push(1);
                v.put(out);
            }
            ConfigValue::Float(v) => {
                out.push(2);
                v.put(out);
            }
            ConfigValue::Bool(v) => out.extend_from_slice(&[3, u8::from(*v)]),
            ConfigValue::List(v) => {
                out.push(4);
                v.put(out);
            }
            ConfigValue::Table(v) => {
                out.push(5);
                u32::try_from(v.len()).unwrap_or(u32::MAX).put(out);
                for (key, node) in v {
                    key.put(out);
                    node.put(out);
                }
            }
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        node(input, 0)
    }
}

fn node(input: &mut &[u8], depth: u32) -> Option<ConfigNode> {
    if depth > MAX_DEPTH {
        return None;
    }
    let line = u32::take(input)?;
    let value = match u8::take(input)? {
        0 => ConfigValue::Text(String::take(input)?),
        1 => ConfigValue::Integer(i64::take(input)?),
        2 => ConfigValue::Float(f64::take(input)?),
        3 => ConfigValue::Bool(u8::take(input)? != 0),
        4 => ConfigValue::List(
            (0..u32::take(input)?)
                .map(|_| node(input, depth + 1))
                .collect::<Option<_>>()?,
        ),
        5 => ConfigValue::Table(
            (0..u32::take(input)?)
                .map(|_| Some((String::take(input)?, node(input, depth + 1)?)))
                .collect::<Option<_>>()?,
        ),
        _ => return None,
    };
    Some(ConfigNode { line, value })
}
