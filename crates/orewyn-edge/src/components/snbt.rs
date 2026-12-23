//! NBT written as text. Vanilla saves the `nbt` of a block predicate this way.

use std::fmt::Write as _;

use orewyn_protocol::{Nbt, NbtCompound, NbtList};

/// The deepest nesting that is read: a predicate on real block data is far flatter.
const MAX_DEPTH: u8 = 64;

/// A compound from its text; `None` for text that is not one.
pub(super) fn parse(text: &str) -> Option<NbtCompound> {
    let mut reader = Reader { rest: text };
    let Nbt::Compound(compound) = reader.value(0)? else {
        return None;
    };
    reader.rest.trim().is_empty().then_some(compound)
}

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn eat(&mut self, c: char) -> bool {
        self.rest = self.rest.trim_start();
        let found = self.rest.strip_prefix(c);
        if let Some(rest) = found {
            self.rest = rest;
        }
        found.is_some()
    }

    /// The items up to `end`, separated by commas.
    fn items(&mut self, end: char, mut item: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        while !self.eat(end) {
            item(self)?;
            if !self.eat(',') {
                return self.eat(end).then_some(());
            }
        }
        Some(())
    }

    fn value(&mut self, depth: u8) -> Option<Nbt> {
        if depth > MAX_DEPTH {
            return None;
        }
        if self.eat('{') {
            let mut out = NbtCompound::new();
            self.items('}', |r| {
                let key = r.word()?.0;
                r.eat(':').then_some(())?;
                out.insert(key, r.value(depth + 1)?);
                Some(())
            })?;
            return Some(Nbt::Compound(out));
        }
        if self.eat('[') {
            return self.list(depth);
        }
        let (word, quoted) = self.word()?;
        Some(if quoted {
            Nbt::String(word)
        } else {
            scalar(word)
        })
    }

    fn list(&mut self, depth: u8) -> Option<Nbt> {
        let trimmed = self.rest.trim_start();
        let kind = ["B;", "I;", "L;"]
            .into_iter()
            .find(|k| trimmed.starts_with(k));
        self.rest = kind.map_or(trimmed, |k| trimmed.get(k.len()..).unwrap_or_default());
        let mut items = Vec::new();
        self.items(']', |r| {
            items.push(r.value(depth + 1)?);
            Some(())
        })?;
        let Some(kind) = kind else {
            return NbtList::new(items).ok().map(Nbt::List);
        };
        match kind {
            "B;" => items
                .iter()
                .map(|n| match n {
                    Nbt::Byte(v) => Some(*v),
                    _ => None,
                })
                .collect::<Option<_>>()
                .map(Nbt::ByteArray),
            "I;" => items
                .iter()
                .map(|n| match n {
                    Nbt::Int(v) => Some(*v),
                    _ => None,
                })
                .collect::<Option<_>>()
                .map(Nbt::IntArray),
            _ => items
                .iter()
                .map(|n| match n {
                    Nbt::Long(v) => Some(*v),
                    _ => None,
                })
                .collect::<Option<_>>()
                .map(Nbt::LongArray),
        }
    }

    /// A quoted string, or a bare word; whether it was quoted.
    fn word(&mut self) -> Option<(String, bool)> {
        self.rest = self.rest.trim_start();
        if let Some(quote) = self.rest.chars().next().filter(|c| matches!(c, '"' | '\'')) {
            let mut out = String::new();
            let mut chars = self.rest.char_indices().skip(1);
            while let Some((at, c)) = chars.next() {
                match c {
                    '\\' => out.push(chars.next()?.1),
                    c if c == quote => {
                        self.rest = self.rest.get(at + 1..)?;
                        return Some((out, true));
                    }
                    c => out.push(c),
                }
            }
            return None;
        }
        let end = self.rest.find(|c| !bare(c)).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at_checked(end)?;
        self.rest = rest;
        (!word.is_empty()).then(|| (word.to_owned(), false))
    }
}

fn bare(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+')
}

/// A number by its suffix, `true`, `false`, or else a string.
fn scalar(word: String) -> Nbt {
    let split = |suffix: char| {
        word.strip_suffix(suffix)
            .or_else(|| word.strip_suffix(suffix.to_ascii_uppercase()))
    };
    let number = match word.as_str() {
        "true" => Some(Nbt::Byte(1)),
        "false" => Some(Nbt::Byte(0)),
        _ => None,
    };
    number
        .or_else(|| split('b')?.parse().ok().map(Nbt::Byte))
        .or_else(|| split('s')?.parse().ok().map(Nbt::Short))
        .or_else(|| split('l')?.parse().ok().map(Nbt::Long))
        .or_else(|| split('f')?.parse().ok().map(Nbt::Float))
        .or_else(|| split('d')?.parse().ok().map(Nbt::Double))
        .or_else(|| word.parse().ok().map(Nbt::Int))
        .or_else(|| {
            word.contains('.')
                .then(|| word.parse().ok().map(Nbt::Double))?
        })
        .unwrap_or(Nbt::String(word))
}

/// The text of a tag.
pub(super) fn write(nbt: &Nbt) -> String {
    let mut out = String::new();
    push(&mut out, nbt);
    out
}

fn quoted(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
}

fn joined<T>(
    out: &mut String,
    items: impl IntoIterator<Item = T>,
    mut one: impl FnMut(&mut String, T),
) {
    for (at, item) in items.into_iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        one(out, item);
    }
}

fn push(out: &mut String, nbt: &Nbt) {
    // Writing into a `String` cannot fail.
    let _ = match nbt {
        Nbt::Byte(v) => write!(out, "{v}b"),
        Nbt::Short(v) => write!(out, "{v}s"),
        Nbt::Int(v) => write!(out, "{v}"),
        Nbt::Long(v) => write!(out, "{v}L"),
        Nbt::Float(v) => write!(out, "{v:?}f"),
        Nbt::Double(v) => write!(out, "{v:?}d"),
        Nbt::String(s) => {
            quoted(out, s);
            Ok(())
        }
        Nbt::ByteArray(items) => {
            out.push_str("[B;");
            joined(out, items, |o, v| push(o, &Nbt::Byte(*v)));
            out.write_char(']')
        }
        Nbt::IntArray(items) => {
            out.push_str("[I;");
            joined(out, items, |o, v| push(o, &Nbt::Int(*v)));
            out.write_char(']')
        }
        Nbt::LongArray(items) => {
            out.push_str("[L;");
            joined(out, items, |o, v| push(o, &Nbt::Long(*v)));
            out.write_char(']')
        }
        Nbt::List(list) => {
            out.push('[');
            joined(out, list.items(), push);
            out.write_char(']')
        }
        Nbt::Compound(c) => {
            out.push('{');
            joined(out, c.iter(), |o, (key, value)| {
                if !key.is_empty() && key.chars().all(bare) {
                    o.push_str(key);
                } else {
                    quoted(o, key);
                }
                o.push(':');
                push(o, value);
            });
            out.write_char('}')
        }
    };
}
