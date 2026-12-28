//! Reads the parts of a span that the host sends with an event's text. The
//! host checked them, so a part that does not read is dropped.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::extra::{Click, Content, Extra, Hover};
use super::super::{Span, Text};
use super::EXTRAS;

fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, rest) = b.split_at_checked(n)?;
    *b = rest;
    Some(head)
}

fn block<'a>(b: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = take(b, 4)?.try_into().ok()?;
    take(b, usize::try_from(u32::from_le_bytes(len)).ok()?)
}

fn utf8(b: &[u8]) -> Option<String> {
    String::from_utf8(b.to_vec()).ok()
}

/// A text of [`Text::to_wire`]'s form, or `None` for bytes that do not read.
pub(crate) fn text(mut bytes: &[u8]) -> Option<Text> {
    let mut spans = Vec::new();
    while !bytes.is_empty() {
        let head = take(&mut bytes, 2)?;
        let (style, color_len) = (head[0], usize::from(head[1]));
        let color = utf8(take(&mut bytes, color_len)?)?;
        let words = utf8(block(&mut bytes)?)?;
        let extra = if style & EXTRAS == 0 {
            None
        } else {
            Some(Box::new(parts(block(&mut bytes)?)?))
        };
        spans.push(Span {
            text: words,
            color: (!color.is_empty()).then_some(color),
            style: style & !EXTRAS,
            extra,
        });
    }
    Some(Text(spans))
}

/// The parts of one block, or `None` for bytes that do not read.
pub(crate) fn parts(mut bytes: &[u8]) -> Option<Extra> {
    let mut extra = Extra::default();
    let mut with = Vec::new();
    while !bytes.is_empty() {
        let tag = take(&mut bytes, 1)?[0];
        let value = block(&mut bytes)?;
        match tag {
            1 => extra.click = Some(Click::Run(utf8(value)?)),
            2 => extra.click = Some(Click::Suggest(utf8(value)?)),
            3 => extra.click = Some(Click::Url(utf8(value)?)),
            4 => extra.click = Some(Click::Copy(utf8(value)?)),
            5 => extra.hover = Some(Hover::Text(text(value)?)),
            6 => {
                let (&count, id) = value.split_first()?;
                let id = utf8(id)?;
                extra.hover = Some(Hover::Item { id, count });
            }
            7 => extra.content = Content::Translate(Vec::new()),
            8 => with.push(text(value)?),
            9 => extra.content = Content::Keybind,
            10 => extra.insertion = Some(utf8(value)?),
            11 => extra.font = Some(utf8(value)?),
            12 => extra.shadow = Some(u32::from_le_bytes(value.try_into().ok()?)),
            _ => return None,
        }
    }
    if let Content::Translate(args) = &mut extra.content {
        *args = with;
    }
    Some(extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Rgb;

    #[test]
    fn written_parts_read_back() {
        let sent = Text::translate("a.key", [Text::plain("Ann").hover_item("stone", 2)])
            .run_command("/spawn")
            .hover(Text::keybind("key.jump"))
            .insertion("Ann")
            .font("uniform")
            .shadow(Rgb(1, 2, 3), 255);
        assert_eq!(text(&sent.to_wire()), Some(sent));
    }
}
