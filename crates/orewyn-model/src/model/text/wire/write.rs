//! The bytes of a text that goes to a plugin.

use super::super::extra::{Click, Content, Extra, Hover};
use super::super::{Span, Text};
use super::EXTRAS;

/// Bytes with a four-byte length, little-endian.
fn block(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn part(out: &mut Vec<u8>, tag: u8, value: &[u8]) {
    out.push(tag);
    block(out, value);
}

fn span(out: &mut Vec<u8>, span: &Span) {
    let extra = span.extra.as_deref();
    out.push(span.style.0 | if extra.is_some() { EXTRAS } else { 0 });
    let color = span.color.as_deref().unwrap_or_default().as_bytes();
    let color = &color[..color.len().min(255)];
    out.push(u8::try_from(color.len()).unwrap_or(0));
    out.extend_from_slice(color);
    block(out, span.text.as_bytes());
    if let Some(extra) = extra {
        block(out, &extra.to_parts());
    }
}

impl Text {
    /// The bytes that [`Text::from_wire`] reads. Plugin clicks are left out.
    #[must_use]
    pub fn to_wire(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.spans.iter().for_each(|s| span(&mut out, s));
        out
    }
}

impl Extra {
    /// The block of parts that [`Extra::from_parts`] reads.
    #[must_use]
    pub fn to_parts(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match &self.click {
            Some(Click::Run(v)) => part(&mut out, 1, v.as_bytes()),
            Some(Click::Suggest(v)) => part(&mut out, 2, v.as_bytes()),
            Some(Click::Url(v)) => part(&mut out, 3, v.as_bytes()),
            Some(Click::Copy(v)) => part(&mut out, 4, v.as_bytes()),
            // Only a sent message offers one, and no event carries that.
            Some(Click::Plugin(_)) | None => {}
        }
        match &self.hover {
            Some(Hover::Text(shown)) => part(&mut out, 5, &shown.to_wire()),
            Some(Hover::Item { id, count }) => {
                let mut item = vec![*count];
                item.extend_from_slice(id.as_bytes());
                part(&mut out, 6, &item);
            }
            None => {}
        }
        match &self.content {
            Content::Literal => {}
            Content::Translate(with) => {
                part(&mut out, 7, &[]);
                for argument in with {
                    part(&mut out, 8, &argument.to_wire());
                }
            }
            Content::Keybind => part(&mut out, 9, &[]),
        }
        if let Some(v) = &self.insertion {
            part(&mut out, 10, v.as_bytes());
        }
        if let Some(v) = &self.font {
            part(&mut out, 11, v.as_bytes());
        }
        if let Some(v) = self.shadow {
            part(&mut out, 12, &v.to_le_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_parts_read_back() {
        let extra = Extra {
            click: Some(Click::Run("/spawn".into())),
            hover: Some(Hover::Text(Text::translated("a.key"))),
            content: Content::Translate(vec![Text::plain("Ann")]),
            insertion: Some("Ann".into()),
            font: Some("minecraft:uniform".into()),
            shadow: Some(0xff11_2233),
        };
        assert_eq!(Extra::from_parts(&extra.to_parts(), &|_| true), Ok(extra));
    }

    #[test]
    fn a_written_text_reads_back() {
        let mut text = Text::plain("[Red] ");
        text.spans[0].color = Some("red".into());
        text.spans.extend(Text::translated("a.key").spans);
        assert_eq!(Text::from_wire(&text.to_wire(), &|_| true), Ok(text));
    }
}
