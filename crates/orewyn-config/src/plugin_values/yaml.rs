//! A YAML settings file as a tree with the line of each value. `saphyr-parser`
//! gives the events of YAML 1.2; the tree is built here, and what the settings
//! do not take is refused while it is read
//! ([ADR-2816](../../../../docs/adr/ADR-2816-plugin-settings-can-be-yaml.md)).

use std::borrow::Cow;
use std::collections::BTreeSet;

use orewyn_shared::world::config::{ConfigNode, ConfigValue};
use saphyr_parser::{Event, Marker, ParseOptions, Parser, ScalarStyle, Span, StrInput, Tag};

pub(super) mod add;
mod scalar;
#[cfg(test)]
mod tests;

/// The most lists and tables inside one another. The walk calls itself.
const MAX_DEPTH: u32 = 100;
const TOO_DEEP: &str = "nested too deeply";

/// A `null` is not set: the entry or item is left out. An empty file is an
/// empty table.
pub(super) fn tree(text: &str) -> Result<ConfigNode, String> {
    // Some editors write a byte order mark, which the TOML reader accepts too.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // It counts block collections only; `open` counts all of them.
    let options = ParseOptions::default().max_block_depth(MAX_DEPTH as usize);
    let mut reader = Reader(Parser::new_from_str_with_options(text, options));
    let value = reader.document()?;
    Ok(ConfigNode { line: 1, value })
}

fn told(at: Marker, why: &str) -> String {
    let column = at.col().saturating_add(1);
    format!("line {}, column {column}: {why}", at.line())
}

fn line(span: Span) -> u32 {
    u32::try_from(span.start.line()).unwrap_or(u32::MAX)
}

/// Refuses an anchor and a tag. Without anchors, nothing expands.
fn bare(anchor: usize, tag: Option<&Cow<'_, Tag>>, span: Span) -> Result<(), String> {
    match (anchor, tag) {
        (0, None) => Ok(()),
        (0, Some(_)) => Err(told(span.start, "tags are not allowed")),
        _ => Err(told(span.start, "anchors and aliases are not allowed")),
    }
}

struct Reader<'a>(Parser<'a, StrInput<'a>>);

impl<'a> Reader<'a> {
    /// The next event. Nothing is read after an error: the parser can give the
    /// same one without end.
    fn next(&mut self) -> Result<(Event<'a>, Span), String> {
        match self.0.next_event() {
            Some(Ok(event)) => Ok(event),
            Some(Err(e)) => {
                let why = match e.info() {
                    "recursion limit exceeded" => TOO_DEEP,
                    why => why,
                };
                Err(told(*e.marker(), why))
            }
            None => Err("the file ends too early".to_owned()),
        }
    }

    /// The table of the one document that the file may hold.
    fn document(&mut self) -> Result<ConfigValue, String> {
        let empty = ConfigValue::Table(Vec::new());
        // The start of the stream, then that of a document or the end.
        self.next()?;
        if matches!(self.next()?.0, Event::StreamEnd) {
            return Ok(empty);
        }
        let (event, span) = self.next()?;
        let value = match event {
            Event::MappingStart(..) => self.value(event, span, 0)?.unwrap_or(empty),
            // `---` with nothing after it.
            Event::Scalar(text, ScalarStyle::Plain, 0, None) if text.is_empty() => empty,
            _ => return Err(told(span.start, "the file is not a table")),
        };
        // The end of the document, then that of the stream.
        self.next()?;
        match self.next()? {
            (Event::StreamEnd, _) => Ok(value),
            (_, span) => Err(told(span.start, "a second document is not allowed")),
        }
    }

    /// The value that starts with `event`, inside `depth` lists and tables;
    /// `None` for `null`.
    fn value(
        &mut self,
        event: Event<'a>,
        span: Span,
        depth: u32,
    ) -> Result<Option<ConfigValue>, String> {
        let value = match event {
            Event::Scalar(text, style, anchor, tag) => {
                bare(anchor, tag.as_ref(), span)?;
                if style == ScalarStyle::Plain {
                    return scalar::plain(&text).map_err(|why| told(span.start, why));
                }
                ConfigValue::Text(text.into_owned())
            }
            Event::SequenceStart(anchor, tag) => {
                bare(anchor, tag.as_ref(), span)?;
                self.list(open(depth, span)?)?
            }
            Event::MappingStart(anchor, tag) => {
                bare(anchor, tag.as_ref(), span)?;
                self.table(open(depth, span)?)?
            }
            _ => return Err(told(span.start, "anchors and aliases are not allowed")),
        };
        Ok(Some(value))
    }

    fn list(&mut self, depth: u32) -> Result<ConfigValue, String> {
        let mut items = Vec::new();
        loop {
            let (event, span) = self.next()?;
            if matches!(event, Event::SequenceEnd) {
                return Ok(ConfigValue::List(items));
            }
            if let Some(value) = self.value(event, span, depth)? {
                let line = line(span);
                items.push(ConfigNode { line, value });
            }
        }
    }

    fn table(&mut self, depth: u32) -> Result<ConfigValue, String> {
        let mut keys = BTreeSet::new();
        let mut entries = Vec::new();
        loop {
            let (event, span) = self.next()?;
            if matches!(event, Event::MappingEnd) {
                return Ok(ConfigValue::Table(entries));
            }
            let key = key(event, span)?;
            if !keys.insert(key.clone()) {
                return Err(told(span.start, "a key is there twice"));
            }
            let line = line(span);
            let (event, span) = self.next()?;
            if let Some(value) = self.value(event, span, depth)? {
                entries.push((key, ConfigNode { line, value }));
            }
        }
    }
}

/// The depth inside a list or table that opens at `depth`.
fn open(depth: u32, span: Span) -> Result<u32, String> {
    if depth >= MAX_DEPTH {
        return Err(told(span.start, TOO_DEEP));
    }
    Ok(depth + 1)
}

/// A key is text, whatever it looks like: `1:` is the key `1`.
fn key(event: Event<'_>, span: Span) -> Result<String, String> {
    let refused = |why| Err(told(span.start, why));
    match event {
        Event::Scalar(text, style, anchor, tag) => {
            bare(anchor, tag.as_ref(), span)?;
            match &*text {
                "" => refused("a key is empty"),
                "<<" if style == ScalarStyle::Plain => refused("merge keys are not allowed"),
                _ => Ok(text.into_owned()),
            }
        }
        Event::SequenceStart(..) | Event::MappingStart(..) => refused("a key is a list or a table"),
        _ => refused("anchors and aliases are not allowed"),
    }
}
