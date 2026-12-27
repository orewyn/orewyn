//! A tag as the text that vanilla shows for it: SNBT in one line, coloured by its syntax.

use std::fmt::Write as _;

use super::{compounds, literal};
use crate::wire::{Nbt, NbtCompound};

/// The deepest that vanilla shows.
const DEPTH: u8 = 64;
/// The most items of an array, or of a long list, that vanilla shows.
const ITEMS: usize = 128;

const KEY: &str = "aqua";
const STRING: &str = "green";
const NUMBER: &str = "gold";
const TYPE: &str = "red";
const FOLDED: &str = "gray";

/// The text of `tag`; without `colored`, the same text with no colours.
pub(super) fn pretty(tag: &Nbt, colored: bool) -> Result<NbtCompound, String> {
    let mut printer = Printer {
        parts: Vec::new(),
        colored,
    };
    printer.tag(tag, 0);
    Ok(literal("").with("extra", compounds(&printer.parts)?))
}

struct Printer {
    parts: Vec<Nbt>,
    colored: bool,
}

impl Printer {
    fn put(&mut self, text: &str, color: Option<&str>) {
        let mut part = literal(text);
        if let Some(color) = color.filter(|_| self.colored) {
            part.insert("color", Nbt::String(color.to_owned()));
        }
        self.parts.push(Nbt::Compound(part));
    }

    fn plain(&mut self, text: &str) {
        self.put(text, None);
    }

    fn number(&mut self, value: &str, suffix: &str) {
        self.put(value, Some(NUMBER));
        if !suffix.is_empty() {
            self.put(suffix, Some(TYPE));
        }
    }

    /// A string in quotes, of which only the inside is coloured.
    fn quoted(&mut self, text: &str, color: &str) {
        let (quote, inside) = escaped(text);
        self.plain(&quote.to_string());
        self.put(&inside, Some(color));
        self.plain(&quote.to_string());
    }

    fn tag(&mut self, tag: &Nbt, depth: u8) {
        match tag {
            Nbt::Byte(v) => self.number(&v.to_string(), "b"),
            Nbt::Short(v) => self.number(&v.to_string(), "s"),
            Nbt::Int(v) => self.number(&v.to_string(), ""),
            Nbt::Long(v) => self.number(&v.to_string(), "L"),
            Nbt::Float(v) => self.number(&java(f64::from(*v), &format!("{v:e}")), "f"),
            Nbt::Double(v) => self.number(&java(*v, &format!("{v:e}")), "d"),
            Nbt::String(text) => self.quoted(text, STRING),
            Nbt::ByteArray(a) => self.array("B", a.iter().map(ToString::to_string), "b"),
            Nbt::IntArray(a) => self.array("I", a.iter().map(ToString::to_string), ""),
            Nbt::LongArray(a) => self.array("L", a.iter().map(ToString::to_string), "L"),
            Nbt::List(list) => self.list(list.items(), depth),
            Nbt::Compound(c) => self.compound(c, depth),
        }
    }

    fn array(&mut self, kind: &str, items: impl ExactSizeIterator<Item = String>, suffix: &str) {
        let count = items.len();
        self.plain("[");
        self.put(kind, Some(TYPE));
        self.plain(";");
        for (at, item) in items.take(ITEMS).enumerate() {
            self.plain(" ");
            self.number(&item, suffix);
            if at + 1 != count {
                self.plain(",");
            }
        }
        if count > ITEMS {
            self.put("<...>", Some(FOLDED));
        }
        self.plain("]");
    }

    fn list(&mut self, items: &[Nbt], depth: u8) {
        self.plain("[");
        if !items.is_empty() && depth >= DEPTH {
            self.put("<...>", Some(FOLDED));
        } else {
            // Only a long list with more than numbers is cut short.
            let number = |i: &Nbt| {
                !matches!(
                    i,
                    Nbt::String(_)
                        | Nbt::List(_)
                        | Nbt::Compound(_)
                        | Nbt::ByteArray(_)
                        | Nbt::IntArray(_)
                        | Nbt::LongArray(_)
                )
            };
            let cut = items.len() > ITEMS && !items.iter().all(number);
            let shown = if cut { ITEMS } else { items.len() };
            for (at, item) in items.iter().take(shown).enumerate() {
                self.tag(item, depth + 1);
                if at + 1 != items.len() {
                    self.plain(",");
                    self.plain(" ");
                }
            }
            if cut {
                self.put("<...>", Some(FOLDED));
            }
        }
        self.plain("]");
    }

    /// ponytail: the keys are in the order that the instance holds them, and vanilla shows
    /// them in that of a Java hash map. Upgrade path: sort them by their Java hash.
    fn compound(&mut self, compound: &NbtCompound, depth: u8) {
        self.plain("{");
        let count = compound.iter().count();
        if count > 0 && depth >= DEPTH {
            self.put("<...>", Some(FOLDED));
        } else {
            for (at, (key, value)) in compound.iter().enumerate() {
                let bare =
                    |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-');
                if !key.is_empty() && key.chars().all(bare) {
                    self.put(key, Some(KEY));
                } else {
                    self.quoted(key, KEY);
                }
                self.plain(":");
                self.plain(" ");
                self.tag(value, depth + 1);
                if at + 1 != count {
                    self.plain(",");
                    self.plain(" ");
                }
            }
        }
        self.plain("}");
    }
}

/// The quote that vanilla puts around `text`, and the text escaped for it: the other one
/// than the first quote in the text.
fn escaped(text: &str) -> (char, String) {
    let first = text.chars().find(|c| matches!(c, '"' | '\''));
    let quote = if first == Some('"') { '\'' } else { '"' };
    let mut inside = String::new();
    for c in text.chars() {
        match c {
            '\\' => inside.push_str("\\\\"),
            '\u{8}' => inside.push_str("\\b"),
            '\t' => inside.push_str("\\t"),
            '\n' => inside.push_str("\\n"),
            '\u{c}' => inside.push_str("\\f"),
            '\r' => inside.push_str("\\r"),
            // Writing into a `String` cannot fail.
            c if c < ' ' => {
                let _ = write!(inside, "\\x{:02X}", u32::from(c));
            }
            c => {
                if c == quote {
                    inside.push('\\');
                }
                inside.push(c);
            }
        }
    }
    (quote, inside)
}

/// A float as Java writes it, from its value and Rust's shortest digits of it in the form
/// `1.5e7`.
fn java(value: f64, digits: &str) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return format!("{}Infinity", if value < 0.0 { "-" } else { "" });
    }
    let (mantissa, exponent) = digits.split_once('e').unwrap_or((digits, "0"));
    let exponent: i32 = exponent.parse().unwrap_or_default();
    let (sign, mantissa) = mantissa
        .strip_prefix('-')
        .map_or(("", mantissa), |m| ("-", m));
    let figures = mantissa.replace('.', "");
    if value != 0.0 && !(-3..7).contains(&exponent) {
        let (head, tail) = figures.split_at(1);
        let tail = if tail.is_empty() { "0" } else { tail };
        return format!("{sign}{head}.{tail}E{exponent}");
    }
    let Ok(places) = usize::try_from(exponent) else {
        let zeros = "0".repeat(usize::try_from(-exponent - 1).unwrap_or_default());
        return format!("{sign}0.{zeros}{figures}");
    };
    let whole = format!("{figures:0<width$}", width = places + 1);
    let (head, tail) = whole.split_at(places + 1);
    let tail = if tail.is_empty() { "0" } else { tail };
    format!("{sign}{head}.{tail}")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::*;
    use crate::wire::snbt;

    fn text(tag: &str) -> String {
        let held = snbt::parse(&format!("{{v:{tag}}}")).unwrap();
        let shown = pretty(held.get("v").unwrap(), true).unwrap();
        let Some(Nbt::List(parts)) = shown.get("extra") else {
            return String::new();
        };
        let words = parts.items().iter().filter_map(Nbt::as_compound);
        words
            .filter_map(|p| p.get("text").and_then(Nbt::as_str))
            .collect()
    }

    #[test]
    fn a_tag_reads_as_in_vanilla() {
        assert_eq!(text("20.0f"), "20.0f");
        assert_eq!(text("0.001d"), "0.001d");
        assert_eq!(text("12345678.0d"), "1.2345678E7d");
        assert_eq!(text("-1.5d"), "-1.5d");
        assert_eq!(text(r#""say \"hi\"""#), r#"'say "hi"'"#);
        assert_eq!(
            text(r#"{a:1b,"b c":[1s,2s],d:{}}"#),
            r#"{a: 1b, "b c": [1s, 2s], d: {}}"#
        );
        assert_eq!(text("[I;1,2]"), "[I; 1, 2]");
    }
}
