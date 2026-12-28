//! The bytes that carry a text across a host contract.

use alloc::vec::Vec;

use super::extra::{Click, Content, Extra, Hover};
use super::{Span, Text};

mod read;

pub(crate) use read::parts as read_parts;
#[cfg(orewyn_worlds)]
pub(crate) use read::text as read_text;

/// The bit of the style byte that says that an extras block follows the words.
const EXTRAS: u8 = 0x80;

/// Bytes with a four-byte length, little-endian.
pub(crate) fn block(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn part(out: &mut Vec<u8>, tag: u8, value: &[u8]) {
    out.push(tag);
    block(out, value);
}

fn span(out: &mut Vec<u8>, span: &Span) {
    let extra = span.extra.as_deref();
    out.push(span.style | if extra.is_some() { EXTRAS } else { 0 });
    let color = span.color.as_deref().unwrap_or_default().as_bytes();
    let color = &color[..color.len().min(255)];
    out.push(u8::try_from(color.len()).unwrap_or(0));
    out.extend_from_slice(color);
    block(out, span.text.as_bytes());
    if let Some(extra) = extra {
        block(out, &parts(extra));
    }
}

/// The parts, each a tag byte and a value. The host reads the same tags.
pub(crate) fn parts(extra: &Extra) -> Vec<u8> {
    let mut out = Vec::new();
    match &extra.click {
        Some(Click::Run(v)) => part(&mut out, 1, v.as_bytes()),
        Some(Click::Suggest(v)) => part(&mut out, 2, v.as_bytes()),
        Some(Click::Url(v)) => part(&mut out, 3, v.as_bytes()),
        Some(Click::Copy(v)) => part(&mut out, 4, v.as_bytes()),
        Some(Click::Plugin {
            id,
            data,
            uses,
            lasts,
        }) => {
            let millis = u32::try_from(lasts.as_millis()).unwrap_or(u32::MAX);
            let mut value = Vec::new();
            value.extend_from_slice(&id.to_le_bytes());
            value.extend_from_slice(&uses.to_le_bytes());
            value.extend_from_slice(&millis.to_le_bytes());
            value.extend_from_slice(data.as_bytes());
            part(&mut out, 13, &value);
        }
        None => {}
    }
    match &extra.hover {
        Some(Hover::Text(text)) => part(&mut out, 5, &text.to_wire()),
        Some(Hover::Item { id, count }) => {
            let mut item = alloc::vec![*count];
            item.extend_from_slice(id.as_bytes());
            part(&mut out, 6, &item);
        }
        None => {}
    }
    match &extra.content {
        Content::Literal => {}
        Content::Translate(with) => {
            part(&mut out, 7, &[]);
            for argument in with {
                part(&mut out, 8, &argument.to_wire());
            }
        }
        Content::Keybind => part(&mut out, 9, &[]),
    }
    if let Some(v) = &extra.insertion {
        part(&mut out, 10, v.as_bytes());
    }
    if let Some(v) = &extra.font {
        part(&mut out, 11, v.as_bytes());
    }
    if let Some(v) = extra.shadow {
        part(&mut out, 12, &v.to_le_bytes());
    }
    out
}

impl Text {
    /// The bytes that carry a text across a host contract. Each span has its style bits, the
    /// colour's length (one byte, 0 for none) and bytes. Then it has the text's length
    /// (four bytes, little-endian) and bytes. A span with [`Extra`] parts has the style bit 128
    /// and its parts after the text.
    #[cfg_attr(
        not(orewyn_worlds),
        allow(dead_code, reason = "used by the display and menu calls")
    )]
    pub(crate) fn to_wire(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.0.iter().for_each(|s| span(&mut out, s));
        out
    }
}
