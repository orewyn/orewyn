//! A JSON settings file as a tree with the line of each value. `serde_json`
//! checks the syntax and reads each string; its values keep no lines, so the
//! tree is walked here.

use std::collections::BTreeSet;

use orewyn_shared::world::config::{ConfigNode, ConfigValue};
use serde_json::error::Category;

use crate::toml_error::told;

pub(super) mod add;

/// The most objects and arrays inside one another. The walk calls itself.
const MAX_DEPTH: u32 = 64;

/// A `null` is not set: the entry or item is left out.
pub(super) fn tree(text: &str) -> Result<ConfigNode, String> {
    let text = strip_mark(text);
    serde_json::from_str::<serde::de::IgnoredAny>(text).map_err(|e| syntax(&e))?;
    let mut walk = Walk {
        text,
        at: 0,
        line: 1,
    };
    walk.skip();
    if walk.peek() != Some(b'{') {
        return Err(walk.error(walk.at, "the file is not an object"));
    }
    let value = walk.table(1)?;
    Ok(ConfigNode { line: 1, value })
}

/// Some editors write a byte order mark, which the TOML reader accepts too.
fn strip_mark(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// An error of `serde_json` without its line: it can be a secret.
fn syntax(e: &serde_json::Error) -> String {
    let reason = e.to_string();
    let reason = reason.split(" at line ").next().unwrap_or_default();
    let reason = match e.classify() {
        Category::Syntax | Category::Eof => reason,
        Category::Io | Category::Data => "not valid JSON",
    };
    format!("line {}, column {}: {reason}", e.line(), e.column())
}

/// A place in text that is valid JSON.
struct Walk<'a> {
    text: &'a str,
    at: usize,
    line: u32,
}

impl<'a> Walk<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    /// Goes to the next token. The syntax is checked, so `,` and `:` say nothing.
    fn skip(&mut self) {
        while let Some(b @ (b' ' | b'\t' | b'\r' | b'\n' | b',' | b':')) = self.peek() {
            self.line = self.line.saturating_add(u32::from(b == b'\n'));
            self.at += 1;
        }
    }

    fn error(&self, at: usize, why: &str) -> String {
        told(why, Some(at..at), self.text)
    }

    /// The text of the string that starts here.
    fn string(&mut self) -> Result<String, String> {
        let start = self.at;
        self.at += 1;
        while let Some(b) = self.peek() {
            self.at += if b == b'\\' { 2 } else { 1 };
            if b == b'"' {
                break;
            }
        }
        let token = self.text.get(start..self.at).unwrap_or_default();
        serde_json::from_str(token).map_err(|_| self.error(start, "a string is not valid"))
    }

    /// The number, `true`, `false` or `null` that starts here.
    fn word(&mut self) -> &'a str {
        let start = self.at;
        while self.peek().is_some_and(|b| !b" \t\r\n,:]}".contains(&b)) {
            self.at += 1;
        }
        self.text.get(start..self.at).unwrap_or_default()
    }

    /// The value that starts here; `None` for `null`.
    fn value(&mut self, depth: u32) -> Result<Option<ConfigValue>, String> {
        let start = self.at;
        let value = match self.peek() {
            Some(b'{') => self.table(depth + 1)?,
            Some(b'[') => self.list(depth + 1)?,
            Some(b'"') => ConfigValue::Text(self.string()?),
            _ => match self.word() {
                "null" => return Ok(None),
                "true" => ConfigValue::Bool(true),
                "false" => ConfigValue::Bool(false),
                number => {
                    number_of(number).ok_or_else(|| self.error(start, "a number does not fit"))?
                }
            },
        };
        Ok(Some(value))
    }

    /// Steps over the bracket that opens here.
    fn open(&mut self, depth: u32) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err(self.error(self.at, "nested too deeply"));
        }
        self.at += 1;
        Ok(())
    }

    /// Whether another entry comes before `end`, which is stepped over.
    fn more(&mut self, end: u8) -> bool {
        self.skip();
        let more = self.peek().is_some_and(|b| b != end);
        if !more {
            self.at += 1;
        }
        more
    }

    fn table(&mut self, depth: u32) -> Result<ConfigValue, String> {
        self.open(depth)?;
        let mut keys = BTreeSet::new();
        let mut entries = Vec::new();
        while self.more(b'}') {
            let (at, line) = (self.at, self.line);
            let key = self.string()?;
            if !keys.insert(key.clone()) {
                return Err(self.error(at, "a key is there twice"));
            }
            self.skip();
            if let Some(value) = self.value(depth)? {
                entries.push((key, ConfigNode { line, value }));
            }
        }
        Ok(ConfigValue::Table(entries))
    }

    fn list(&mut self, depth: u32) -> Result<ConfigValue, String> {
        self.open(depth)?;
        let mut items = Vec::new();
        while self.more(b']') {
            let line = self.line;
            if let Some(value) = self.value(depth)? {
                items.push(ConfigNode { line, value });
            }
        }
        Ok(ConfigValue::List(items))
    }
}

/// An integer when it has neither a fraction nor an exponent, as in TOML.
fn number_of(word: &str) -> Option<ConfigValue> {
    if word.contains(['.', 'e', 'E']) {
        let float: f64 = word.parse().ok()?;
        float.is_finite().then_some(ConfigValue::Float(float))
    } else {
        word.parse().ok().map(ConfigValue::Integer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Why `text` is refused. It never says the value.
    fn refused(text: &str) -> String {
        let why = tree(text).unwrap_err();
        assert!(!why.contains("hunter22"), "{why}");
        why
    }

    #[test]
    fn an_error_gives_line_column_and_reason_and_no_text_of_the_file() {
        let why = refused("{\n  \"password\": \"hunter22\" x\n}");
        assert!(why.starts_with("line 2, column 26: expected"), "{why}");
        let why = refused("{\"a\": 1,\n \"a\": \"hunter22\"}");
        assert_eq!(why, "line 2, column 2: a key is there twice");
        assert!(refused("{\"pin\": 99999999999999999999}").contains("does not fit"));
        assert!(refused("{\"a\": 1e999}").contains("line 1"));
        assert!(refused("[\"hunter22\"]").contains("not an object"));
        assert!(refused("\"hunter22\"").contains("not an object"));
        assert!(refused("{\"a\": \"\\ud800\"}").contains("string"));
        assert!(refused("").contains("line 1"));
    }

    #[test]
    fn nesting_is_bounded() {
        let deep = |n: usize| format!("{{\"a\":{}{}}}", "[".repeat(n), "]".repeat(n));
        assert!(tree(&deep(63)).is_ok());
        assert!(refused(&deep(64)).contains("too deeply"));
        assert!(refused(&deep(100_000)).contains("too deeply"));
    }

    #[test]
    fn escapes_nulls_and_a_byte_order_mark_are_read() {
        let got = tree("\u{feff}{\"q\\\"\": \"a\\\\\\\"b\", \"l\": [null, -2, 1.5e1, {}]}");
        let Ok(got) = got else { panic!("{got:?}") };
        assert_eq!(got.get("q\"").and_then(ConfigNode::as_str), Some("a\\\"b"));
        assert_eq!(got.get("l.0").and_then(ConfigNode::as_integer), Some(-2));
        assert_eq!(got.get("l.1").and_then(ConfigNode::as_float), Some(15.0));
        assert_eq!(got.get("l").map(|l| l.items().len()), Some(3));
    }
}
