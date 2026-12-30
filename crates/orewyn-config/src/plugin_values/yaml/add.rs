//! A key added to a YAML file as text: the parser says where each table ends,
//! and the new lines go there, so that comments and order stay.

use saphyr_parser::{Event, Parser, ScalarStyle};

use super::Reader;
use crate::config::plugin_values::add::{Added, comment_lines, quoted};

/// The table that gets the key: the deepest one of its path that is there.
struct Spot {
    /// The parts of the key that are there.
    found: usize,
    /// The column of its keys.
    indent: usize,
    /// Where the next thing after it starts: the line from 1, the column from 0.
    end: Option<(usize, usize)>,
}

/// `text`, which is valid and lacks the key, with it.
pub(in super::super) fn insert(
    text: &str,
    added: &Added<'_>,
    value: &str,
) -> Result<String, String> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let spot = spot(body, &added.parts)?;
    let at = match spot.end {
        Some(end) => text.len() - body.len() + place(body, end, spot.indent),
        None => text.len(),
    };
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let rest = added.parts.get(spot.found..).unwrap_or_default();
    let mut new = String::new();
    if !text
        .get(..at)
        .is_some_and(|t| t.is_empty() || t.ends_with('\n'))
    {
        new.push_str(newline);
    }
    let mut indent = " ".repeat(spot.indent);
    for (i, part) in rest.iter().enumerate() {
        let last = i + 1 == rest.len();
        if last {
            for line in comment_lines(added.comment) {
                new.extend([&indent, "# ", &line, newline]);
            }
        }
        new.extend([&indent, &name(part), ":"]);
        if last {
            new.extend([" ", value]);
        }
        new.push_str(newline);
        indent.push_str("  ");
    }
    let mut out = text.to_owned();
    out.insert_str(at, &new);
    Ok(out)
}

/// A key without quotes when it reads as itself.
fn name(part: &str) -> String {
    let bare = part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        && !["null", "true", "false", "yes", "no", "on", "off"]
            .iter()
            .any(|word| part.eq_ignore_ascii_case(word));
    if bare { part.to_owned() } else { quoted(part) }
}

/// The byte where the lines go: after the last line of the table, before the
/// blank lines and the comments of what follows.
fn place(text: &str, (line, column): (usize, usize), indent: usize) -> usize {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut end = line.saturating_sub(1).min(lines.len());
    let starts_line = lines
        .get(end)
        .is_none_or(|l| l.chars().take(column).all(char::is_whitespace));
    if !starts_line {
        end += 1;
    }
    while let Some(previous) = end.checked_sub(1).and_then(|i| lines.get(i)) {
        let content = previous.trim_start();
        let outside = previous.len() - content.len() <= indent;
        if content.trim_end().is_empty() || (content.starts_with('#') && outside) {
            end -= 1;
        } else {
            break;
        }
    }
    lines.iter().take(end).map(|l| l.len()).sum()
}

fn spot(text: &str, parts: &[&str]) -> Result<Spot, String> {
    let mut reader = Reader(Parser::new_from_str(text));
    // The start of the stream, then that of a document or the end.
    reader.next()?;
    if !matches!(reader.next()?.0, Event::StreamEnd) {
        let (event, span) = reader.next()?;
        if matches!(event, Event::MappingStart(..)) {
            let open = (span.start.line(), span.start.col());
            return reader.find(text, open, parts, 0);
        }
    }
    // Nothing but comments: the key goes at the end.
    Ok(Spot {
        found: 0,
        indent: 0,
        end: None,
    })
}

/// Refuses the table that opened at `open` when it is written as `{...}`.
fn braces(text: &str, open: (usize, usize)) -> Result<(), String> {
    let line = text.lines().nth(open.0.saturating_sub(1));
    if line.and_then(|l| l.chars().nth(open.1)) != Some('{') {
        return Ok(());
    }
    Err(format!(
        "line {}: a table in `{{}}` gets no key; write it on lines",
        open.0
    ))
}

impl Reader<'_> {
    /// Goes through the table that opened at `open`, to the one that gets
    /// `parts`.
    fn find(
        &mut self,
        text: &str,
        open: (usize, usize),
        parts: &[&str],
        found: usize,
    ) -> Result<Spot, String> {
        let mut indent = None;
        loop {
            let (event, span) = self.next()?;
            let Event::Scalar(key, ..) = event else {
                braces(text, open)?;
                return Ok(Spot {
                    found,
                    indent: indent.unwrap_or_default(),
                    end: Some((span.start.line(), span.start.col())),
                });
            };
            indent.get_or_insert_with(|| span.start.col());
            let (event, span) = self.next()?;
            if parts.first() != Some(&&*key) {
                self.pass(&event)?;
                continue;
            }
            return match event {
                Event::MappingStart(..) => {
                    let open = (span.start.line(), span.start.col());
                    self.find(text, open, parts.get(1..).unwrap_or_default(), found + 1)
                }
                Event::Scalar(_, ScalarStyle::Plain, ..) => Err(format!(
                    "line {}: the key or a table of it has no value; remove it",
                    span.start.line()
                )),
                _ => Err("a part of the key is not a table".to_owned()),
            };
        }
    }

    /// Steps over the rest of the value that starts with `event`.
    fn pass(&mut self, event: &Event<'_>) -> Result<(), String> {
        let opens = |e: &Event<'_>| matches!(e, Event::MappingStart(..) | Event::SequenceStart(..));
        let mut depth = usize::from(opens(event));
        while depth > 0 {
            let (next, _) = self.next()?;
            if opens(&next) {
                depth += 1;
            } else if matches!(next, Event::MappingEnd | Event::SequenceEnd) {
                depth -= 1;
            }
        }
        Ok(())
    }
}
