//! A key added to a JSON file as text, so that the rest stays as it was
//! written. JSON has no comments.

use super::{Walk, strip_mark};
use crate::config::plugin_values::add::{Added, quoted};

/// The object that gets the key: the deepest one of its path that is there.
struct Spot {
    /// The parts of the key that are there.
    found: usize,
    open: usize,
    close: usize,
    /// The first key and the end of the last value, when it has any.
    entries: Option<(usize, usize)>,
}

/// `text`, which is valid and lacks the key, with it.
pub(in super::super) fn insert(
    text: &str,
    added: &Added<'_>,
    value: &str,
) -> Result<String, String> {
    let body = strip_mark(text);
    let mark = text.len() - body.len();
    let mut walk = Walk {
        text: body,
        at: 0,
        line: 1,
    };
    walk.skip();
    let spot = walk.find(&added.parts, 0)?;
    let rest = added.parts.get(spot.found..).unwrap_or_default();
    let layout = Layout::of(body, &spot);
    let (at, end, new) = layout.lines(&spot, rest, value);
    let mut out = text.to_owned();
    out.replace_range(mark + at..mark + end, &new);
    Ok(out)
}

/// How the object is written.
struct Layout<'a> {
    one_line: bool,
    newline: &'a str,
    /// The indentation of its `{`, of its keys, and of one level.
    outer: &'a str,
    inner: String,
    step: String,
}

/// The white space that starts the line of `at`, and whether `at` follows it.
fn indent(text: &str, at: usize) -> (&str, bool) {
    let before = text.get(..at).unwrap_or_default();
    let line = before.rsplit('\n').next().unwrap_or_default();
    let white = line.len() - line.trim_start_matches([' ', '\t']).len();
    (line.get(..white).unwrap_or_default(), white == line.len())
}

impl<'a> Layout<'a> {
    fn of(text: &'a str, spot: &Spot) -> Self {
        let outer = indent(text, spot.open).0;
        let own = spot.entries.map(|(first, _)| indent(text, first));
        let inner = match own {
            Some((inner, true)) => inner.to_owned(),
            _ => format!("{outer}  "),
        };
        let step = inner.strip_prefix(outer).filter(|s| !s.is_empty());
        let inside = text.get(spot.open..spot.close).unwrap_or_default();
        Self {
            one_line: spot.entries.is_some() && !inside.contains('\n'),
            newline: if text.contains("\r\n") { "\r\n" } else { "\n" },
            outer,
            step: step.unwrap_or("  ").to_owned(),
            inner,
        }
    }

    /// `"a": {"b": value}` for the parts `a` and `b`.
    fn entry(&self, parts: &[&str], value: &str, indent: &str) -> String {
        match parts {
            [] => value.to_owned(),
            [last] => format!("{}: {value}", quoted(last)),
            [first, rest @ ..] if self.one_line => {
                let inside = self.entry(rest, value, indent);
                format!("{}: {{{inside}}}", quoted(first))
            }
            [first, rest @ ..] => {
                let deeper = format!("{indent}{}", self.step);
                let inside = self.entry(rest, value, &deeper);
                let (key, newline) = (quoted(first), self.newline);
                format!("{key}: {{{newline}{deeper}{inside}{newline}{indent}}}")
            }
        }
    }

    /// What replaces which bytes.
    fn lines(&self, spot: &Spot, parts: &[&str], value: &str) -> (usize, usize, String) {
        let entry = self.entry(parts, value, &self.inner);
        let (newline, inner, outer) = (self.newline, &self.inner, self.outer);
        match spot.entries {
            Some((_, end)) if self.one_line => (end, end, format!(", {entry}")),
            Some((_, end)) => (end, end, format!(",{newline}{inner}{entry}")),
            None => (
                spot.open + 1,
                spot.close,
                format!("{newline}{inner}{entry}{newline}{outer}"),
            ),
        }
    }
}

impl Walk<'_> {
    /// Goes through the object that starts here, to the one that gets `parts`.
    fn find(&mut self, parts: &[&str], found: usize) -> Result<Spot, String> {
        let open = self.at;
        self.at += 1;
        let mut entries: Option<(usize, usize)> = None;
        let mut inside = None;
        while self.more(b'}') {
            let at = self.at;
            let key = self.string()?;
            self.skip();
            if parts.first() == Some(&key.as_str()) {
                if self.peek() != Some(b'{') {
                    return Err(self.error(at, "the key or a table of it is `null`; remove it"));
                }
                inside = Some(self.find(parts.get(1..).unwrap_or_default(), found + 1)?);
            } else {
                // A `null` is a value too: a comma goes after it.
                self.value(1)?;
            }
            entries = Some((entries.map_or(at, |(first, _)| first), self.at));
        }
        Ok(inside.unwrap_or(Spot {
            found,
            open,
            close: self.at - 1,
            entries,
        }))
    }
}
