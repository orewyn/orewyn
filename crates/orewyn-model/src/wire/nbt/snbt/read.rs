//! Reads a compound from its text.

use super::bare;
use crate::wire::nbt::{MAX_DEPTH, Nbt, NbtCompound, NbtList};

/// Why a text is no compound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The text stops making sense at this byte.
    #[error("Invalid NBT at position {0}")]
    Syntax(usize),
    /// Lists and compounds nest deeper than [`MAX_DEPTH`], vanilla's limit.
    #[error("Tried to read NBT tag with too high complexity, depth > {MAX_DEPTH}")]
    TooDeep,
}

/// A compound from its text.
///
/// # Errors
///
/// The text is not one compound, or nests too deeply.
pub fn parse(text: &str) -> Result<NbtCompound, ParseError> {
    let (compound, rest) = parse_start(text)?;
    if !rest.trim().is_empty() {
        return Err(ParseError::Syntax(text.len() - rest.len()));
    }
    Ok(compound)
}

/// The compound that `text` starts with, and what comes after it.
///
/// # Errors
///
/// The text does not start with a compound, or nests too deeply.
pub fn parse_start(text: &str) -> Result<(NbtCompound, &str), ParseError> {
    let mut reader = Reader {
        rest: text,
        deep: false,
    };
    if let Some(Nbt::Compound(compound)) = reader.value(0) {
        return Ok((compound, reader.rest));
    }
    Err(if reader.deep {
        ParseError::TooDeep
    } else {
        ParseError::Syntax(text.len() - reader.rest.len())
    })
}

struct Reader<'a> {
    rest: &'a str,
    /// Whether the nesting went over the limit.
    deep: bool,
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

    fn value(&mut self, depth: usize) -> Option<Nbt> {
        // The root is at depth 0, so this allows `MAX_DEPTH` levels of nesting.
        if depth >= MAX_DEPTH && self.rest.trim_start().starts_with(['{', '[']) {
            self.deep = true;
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

    fn list(&mut self, depth: usize) -> Option<Nbt> {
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
            return NbtList::new(alike(items)).ok().map(Nbt::List);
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

/// The items of one list. As vanilla, a list of mixed types holds compounds, and an item
/// that is none becomes the value under the empty key.
fn alike(items: Vec<Nbt>) -> Vec<Nbt> {
    let first = items.first().map(Nbt::id);
    if items.iter().all(|i| Some(i.id()) == first) {
        return items;
    }
    let wrap = |item| match item {
        Nbt::Compound(c) => Nbt::Compound(c),
        other => Nbt::Compound(NbtCompound::new().with("", other)),
    };
    items.into_iter().map(wrap).collect()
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
