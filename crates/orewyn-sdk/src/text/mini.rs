//! MiniMessage-style tags: `<gold>`, `<bold>`, `<#ff8800>`, `<gradient:red:blue>`.

use alloc::string::String;
use alloc::vec::Vec;

use super::color::{Rgb, color_name, gradient};
use super::{Span, Text, push_span, style};

/// An open tag.
enum Frame {
    Color(String, String),
    Style(String, u8),
    Gradient(Vec<Rgb>, usize),
}

/// Parses MiniMessage-style tags into a [`Text`], a subset of the syntax of
/// [Adventure's MiniMessage](https://docs.advntr.dev/minimessage/format.html).
///
/// | Tag | Effect |
/// |---|---|
/// | `<red>`, `<#ff8800>`, `<color:red>`, `<c:#ff8800>` | Colour |
/// | `<b>` `<bold>`, `<i>` `<em>` `<italic>`, `<u>` `<underlined>`, `<st>` `<strikethrough>`, `<obf>` `<obfuscated>` | Style |
/// | `<gradient:red:#00ff00:blue>` | A colour for each character, through the stops |
/// | `</tag>` | Closes the latest open tag of that name and those opened after it |
/// | `<reset>` | Closes every tag |
///
/// A tag that is not in the table stays as text, and `\<` is a plain `<`.
///
/// ```
/// use orewyn::text::mini;
///
/// let t = mini("<gold>Welcome <bold>back</bold></gold>, <gradient:red:blue>friend</gradient>");
/// assert_eq!(t.plain_text(), "Welcome back, friend");
/// assert_eq!(t.0[1].color.as_deref(), Some("gold"));
/// assert_eq!(t.0[1].style, orewyn::text::style::BOLD);
/// ```
#[must_use]
pub fn mini(source: &str) -> Text {
    let mut out = Text::default();
    let mut stack: Vec<Frame> = Vec::new();
    let mut run = String::new();
    let mut rest = source;
    while let Some(ch) = rest.chars().next() {
        rest = &rest[ch.len_utf8()..];
        if ch == '\\' && rest.starts_with('<') {
            run.push('<');
            rest = &rest[1..];
            continue;
        }
        let tag = rest.find('>').map(|end| &rest[..end]).filter(|_| ch == '<');
        let Some(tag) = tag.filter(|t| known(t)) else {
            run.push(ch);
            continue;
        };
        rest = &rest[tag.len() + 1..];
        flush(&mut out, &mut run, &stack);
        if tag == "reset" {
            while let Some(f) = stack.pop() {
                close(&mut out, f);
            }
        } else if let Some(name) = tag.strip_prefix('/') {
            if let Some(at) = stack.iter().rposition(|f| frame_name(f) == canonical(name)) {
                while stack.len() > at {
                    if let Some(f) = stack.pop() {
                        close(&mut out, f);
                    }
                }
            }
        } else {
            stack.extend(open(tag, char_len(&out)));
        }
    }
    flush(&mut out, &mut run, &stack);
    while let Some(f) = stack.pop() {
        close(&mut out, f);
    }
    out
}

fn known(tag: &str) -> bool {
    tag == "reset"
        || tag
            .strip_prefix('/')
            .is_some_and(|n| !n.is_empty() && !n.contains(':'))
        || open(tag, 0).is_some()
}

fn open(tag: &str, at: usize) -> Option<Frame> {
    if let Some(stops) = tag.strip_prefix("gradient:") {
        let stops: Option<Vec<Rgb>> = stops.split(':').map(Rgb::parse).collect();
        return stops
            .filter(|s| s.len() >= 2)
            .map(|s| Frame::Gradient(s, at));
    }
    if let Some(bits) = style_tag(tag) {
        return Some(Frame::Style(String::from(canonical(tag)), bits));
    }
    let (name, value) = match tag.split_once(':') {
        Some(("color" | "colour" | "c", v)) => ("color", v),
        Some(_) => return None,
        None => (tag, tag),
    };
    color_name(value).map(|c| Frame::Color(String::from(name), c))
}

fn style_tag(tag: &str) -> Option<u8> {
    match tag {
        "b" | "bold" => Some(style::BOLD),
        "i" | "em" | "italic" => Some(style::ITALIC),
        "u" | "underlined" => Some(style::UNDERLINED),
        "st" | "strikethrough" => Some(style::STRIKETHROUGH),
        "obf" | "obfuscated" => Some(style::OBFUSCATED),
        _ => None,
    }
}

/// The one name of a tag that has several spellings.
fn canonical(name: &str) -> &str {
    match name {
        "b" => "bold",
        "i" | "em" => "italic",
        "u" => "underlined",
        "st" => "strikethrough",
        "obf" => "obfuscated",
        "colour" | "c" => "color",
        other => other,
    }
}

fn frame_name(f: &Frame) -> &str {
    match f {
        Frame::Color(name, _) | Frame::Style(name, _) => name,
        Frame::Gradient(..) => "gradient",
    }
}

fn flush(out: &mut Text, run: &mut String, stack: &[Frame]) {
    let color = stack.iter().rev().find_map(|f| match f {
        Frame::Color(_, c) => Some(c.clone()),
        _ => None,
    });
    let bits = stack.iter().fold(0, |b, f| match f {
        Frame::Style(_, s) => b | s,
        _ => b,
    });
    push_span(out, core::mem::take(run), color, bits);
}

/// Closing a gradient colours each character written since it opened.
fn close(out: &mut Text, frame: Frame) {
    let Frame::Gradient(stops, at) = frame else {
        return;
    };
    let tail = split_at_char(out, at);
    let words: String = tail.iter().map(|s| s.text.as_str()).collect();
    let mut styles = tail
        .iter()
        .flat_map(|s| s.text.chars().map(move |_| s.style));
    for span in gradient(&words, &stops, 0).0 {
        let bits = styles.next().unwrap_or(0);
        push_span(out, span.text, span.color, bits);
    }
}

fn char_len(t: &Text) -> usize {
    t.0.iter().map(|s| s.text.chars().count()).sum()
}

/// Removes and returns the spans after the first `at` characters, splitting
/// the span that holds that point. Spans merge as they are written, so a
/// span index would not stay put.
fn split_at_char(t: &mut Text, at: usize) -> Vec<Span> {
    let mut seen = 0;
    for i in 0..t.0.len() {
        let n = t.0[i].text.chars().count();
        if seen + n > at {
            let mut tail = t.0.split_off(i);
            let byte = tail[0]
                .text
                .char_indices()
                .nth(at - seen)
                .map_or(0, |(b, _)| b);
            let rest = tail[0].text.split_off(byte);
            if !tail[0].text.is_empty() {
                t.0.push(tail[0].clone());
            }
            tail[0].text = rest;
            return tail;
        }
        seen += n;
    }
    Vec::new()
}

#[cfg(test)]
mod tests;
