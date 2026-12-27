//! The options between the brackets, and which of them may stand again.

use std::collections::BTreeMap;

use super::KnownType;
use super::reader::Reader;
use crate::model::is_identifier;
use crate::wire::snbt;

pub(super) struct Written<'a> {
    base: char,
    known: KnownType<'a>,
    /// Each option so far, and whether every time it said what is not wanted.
    seen: BTreeMap<String, bool>,
}

impl<'a> Written<'a> {
    pub(super) fn new(base: char, known: KnownType<'a>) -> Self {
        Self {
            base,
            known,
            seen: BTreeMap::new(),
        }
    }

    /// Reads the value of the option `key`, or says that vanilla refuses it.
    pub(super) fn option(&mut self, key: &str, reader: &mut Reader<'_>) -> Option<()> {
        match key {
            "name" | "type" | "gamemode" | "team" => self.wanted_or_not(key, reader),
            "tag" => {
                not(reader);
                reader.word();
                Some(())
            }
            "nbt" => {
                not(reader);
                let (_, rest) = snbt::parse_start(reader.0).ok()?;
                reader.0 = rest;
                Some(())
            }
            "predicate" => {
                not(reader);
                identifier(reader).map(|_| ())
            }
            _ => self.once(key, reader),
        }
    }

    /// One wanted value alone, or any number of unwanted ones.
    fn wanted_or_not(&mut self, key: &str, reader: &mut Reader<'_>) -> Option<()> {
        // A tag of types names no one type, so it counts as unwanted.
        let mut not = not(reader);
        match key {
            "name" => {
                reader.string()?;
            }
            "team" => {
                reader.word();
            }
            "gamemode" => {
                let modes = ["survival", "creative", "adventure", "spectator"];
                modes.contains(&reader.word()).then_some(())?;
            }
            _ if reader.take('#') => {
                identifier(reader)?;
                not = true;
            }
            _ => {
                (self.known)(identifier(reader)?).then_some(())?;
            }
        }
        let before = self.seen.insert(key.to_owned(), not);
        before.is_none_or(|was_not| was_not && not).then_some(())
    }

    fn once(&mut self, key: &str, reader: &mut Reader<'_>) -> Option<()> {
        self.seen
            .insert(key.to_owned(), false)
            .is_none()
            .then_some(())?;
        match key {
            "x" | "y" | "z" | "dx" | "dy" | "dz" => number(reader.number()).map(|_| ()),
            "distance" => range(reader, number).filter(|&min| min >= 0.0).map(|_| ()),
            "level" => range(reader, whole).filter(|&min| min >= 0.0).map(|_| ()),
            // An angle wraps around, so any two ends will do.
            "x_rotation" | "y_rotation" => ends(reader, number).map(|_| ()),
            "limit" if self.base != 's' => (whole(reader.number())? >= 1.0).then_some(()),
            "sort" if self.base != 's' => {
                let sorts = ["nearest", "furthest", "random", "arbitrary"];
                sorts.contains(&reader.word()).then_some(())
            }
            "scores" => braces(reader, |reader| {
                reader.word();
                equals(reader)?;
                range(reader, whole).map(|_| ())
            }),
            "advancements" => braces(reader, |reader| {
                identifier(reader)?;
                equals(reader)?;
                if reader.0.starts_with('{') {
                    braces(reader, |reader| {
                        reader.word();
                        equals(reader)?;
                        boolean(reader)
                    })
                } else {
                    boolean(reader)
                }
            }),
            _ => None,
        }
    }
}

fn not(reader: &mut Reader<'_>) -> bool {
    reader.space();
    let not = reader.take('!');
    reader.space();
    not
}

fn identifier<'a>(reader: &mut Reader<'a>) -> Option<&'a str> {
    let name = reader.run(|c| c.is_ascii_alphanumeric() || "_.-:/".contains(c));
    is_identifier(&full(name)).then_some(name)
}

fn full(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

fn number(text: &str) -> Option<f64> {
    text.parse().ok().filter(|n: &f64| n.is_finite())
}

fn whole(text: &str) -> Option<f64> {
    text.parse::<i32>().ok().map(f64::from)
}

type Read = fn(&str) -> Option<f64>;

/// `5`, `1..`, `..5` or `1..5`: the two ends.
fn ends(reader: &mut Reader<'_>, read: Read) -> Option<(Option<f64>, Option<f64>)> {
    let end = |text: &str| match text {
        "" => Some(None),
        text => read(text).map(Some),
    };
    let min = end(reader.number())?;
    let max = if let Some(rest) = reader.0.strip_prefix("..") {
        reader.0 = rest;
        end(reader.number())?
    } else {
        min
    };
    (min.is_some() || max.is_some()).then_some((min, max))
}

/// A range that is in order; its lower end, or 0.
fn range(reader: &mut Reader<'_>, read: Read) -> Option<f64> {
    let (min, max) = ends(reader, read)?;
    let ordered = min.zip(max).is_none_or(|(min, max)| min <= max);
    let least = min.or(max)?;
    ordered.then_some(least)
}

/// `{entry, entry}`, where a comma may also follow the last one.
fn braces(
    reader: &mut Reader<'_>,
    mut entry: impl FnMut(&mut Reader<'_>) -> Option<()>,
) -> Option<()> {
    reader.expect('{')?;
    loop {
        reader.space();
        if reader.take('}') {
            return Some(());
        }
        entry(reader)?;
        reader.space();
        if !reader.take(',') {
            return reader.expect('}');
        }
    }
}

fn equals(reader: &mut Reader<'_>) -> Option<()> {
    reader.space();
    reader.expect('=')?;
    reader.space();
    Some(())
}

fn boolean(reader: &mut Reader<'_>) -> Option<()> {
    matches!(reader.word(), "true" | "false").then_some(())
}
