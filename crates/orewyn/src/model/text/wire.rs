//! The bytes that carry a text across a host contract. The SDK writes them
//! (`orewyn_sdk::text`), and this module reads them.

use super::extra::{Click, Content, Extra, Hover, PluginClick};
use super::{Span, Style, Text};
use crate::model::is_identifier;

/// The bit of the style byte that says that an extras block follows the words.
const EXTRAS: u8 = 0x80;
/// How deep texts nest: a hover text in a translation argument, and so on.
const MAX_DEPTH: u8 = 8;
/// The most items a hover shows in one stack.
const MAX_COUNT: u8 = 99;
/// The longest data of a plugin click, in bytes.
const MAX_CLICK_DATA: usize = 256;
/// The longest life of a plugin click: a day.
const MAX_CLICK_MILLIS: u32 = 86_400_000;

/// Says whether the data has an item of a name.
pub type KnownItem<'a> = &'a dyn Fn(&str) -> bool;

impl Text {
    /// Reads the bytes that carry a text across a host contract: for each span
    /// its style bits, the colour's length (one byte, 0 for none) and bytes,
    /// then the text's length (four bytes, little-endian) and bytes. With the
    /// style bit 128 an extras block follows: its length (four bytes), then
    /// for each part a tag byte, a length (four bytes) and the value.
    ///
    /// The client leaves on a part that it cannot read, so this refuses it.
    ///
    /// # Errors
    ///
    /// Bytes that end inside a span, that are not UTF-8, that nest too deep,
    /// or a part that the client cannot read.
    pub fn from_wire(bytes: &[u8], known: KnownItem<'_>) -> Result<Self, String> {
        read(bytes, known, 0)
    }
}

fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    let (head, rest) = b.split_at_checked(n).ok_or("the text ends inside a span")?;
    *b = rest;
    Ok(head)
}

/// Bytes with a four-byte length.
fn block<'a>(b: &mut &'a [u8]) -> Result<&'a [u8], String> {
    let len = take(b, 4)?;
    let len = u32::from_le_bytes([len[0], len[1], len[2], len[3]]);
    take(b, usize::try_from(len).unwrap_or(usize::MAX))
}

fn utf8(b: &[u8]) -> Result<String, String> {
    String::from_utf8(b.to_vec()).map_err(|_| "the text is not UTF-8".to_owned())
}

fn read(mut bytes: &[u8], known: KnownItem<'_>, depth: u8) -> Result<Text, String> {
    if depth > MAX_DEPTH {
        return Err(format!("texts nest at most {MAX_DEPTH} deep"));
    }
    let mut spans = Vec::new();
    while !bytes.is_empty() {
        let head = take(&mut bytes, 2)?;
        let (style, color_len) = (head[0], usize::from(head[1]));
        let color = utf8(take(&mut bytes, color_len)?)?;
        let text = utf8(block(&mut bytes)?)?;
        let extra = if style & EXTRAS == 0 {
            None
        } else {
            Some(Box::new(extras(block(&mut bytes)?, known, depth)?))
        };
        spans.push(Span {
            text,
            color: (!color.is_empty()).then_some(color),
            style: Style(style & !EXTRAS),
            extra,
        });
    }
    Ok(Text { spans })
}

fn extras(mut bytes: &[u8], known: KnownItem<'_>, depth: u8) -> Result<Extra, String> {
    let mut extra = Extra::default();
    let mut with = Vec::new();
    while !bytes.is_empty() {
        let tag = take(&mut bytes, 1)?[0];
        let value = block(&mut bytes)?;
        match tag {
            1..=4 => extra.click = Some(click(tag, value)?),
            5 => extra.hover = Some(Hover::Text(read(value, known, depth + 1)?)),
            6 => extra.hover = Some(item(value, known)?),
            7 => extra.content = Content::Translate(Vec::new()),
            8 => with.push(read(value, known, depth + 1)?),
            9 => extra.content = Content::Keybind,
            10 => extra.insertion = Some(chat_string(value)?),
            11 => extra.font = Some(identifier(value)?),
            12 => {
                let argb = value.try_into().map_err(|_| "a shadow colour is 4 bytes")?;
                extra.shadow = Some(u32::from_le_bytes(argb));
            }
            13 => extra.click = Some(Click::Plugin(Box::new(plugin_click(value)?))),
            n => return Err(format!("there is no part of a span with tag {n}")),
        }
    }
    if let Content::Translate(args) = &mut extra.content {
        *args = with;
    }
    Ok(extra)
}

fn click(tag: u8, value: &[u8]) -> Result<Click, String> {
    Ok(match tag {
        1 => Click::Run(chat_string(value)?),
        2 => Click::Suggest(chat_string(value)?),
        3 => Click::Url(url(value)?),
        _ => Click::Copy(utf8(value)?),
    })
}

/// The number (4 bytes), the uses (2), the milliseconds (4), then the data.
fn plugin_click(mut value: &[u8]) -> Result<PluginClick, String> {
    let mut id = [0; 4];
    let mut uses = [0; 2];
    let mut millis = [0; 4];
    id.copy_from_slice(take(&mut value, 4)?);
    uses.copy_from_slice(take(&mut value, 2)?);
    millis.copy_from_slice(take(&mut value, 4)?);
    let (uses, millis) = (u16::from_le_bytes(uses), u32::from_le_bytes(millis));
    if uses == 0 || !(1..=MAX_CLICK_MILLIS).contains(&millis) {
        return Err("a click has at least one use and lasts at most a day".to_owned());
    }
    if value.len() > MAX_CLICK_DATA {
        return Err(format!(
            "the data of a click is at most {MAX_CLICK_DATA} bytes"
        ));
    }
    Ok(PluginClick {
        plugin: String::new(),
        id: u32::from_le_bytes(id),
        data: utf8(value)?,
        uses,
        millis,
        token: 0,
    })
}

/// What the client accepts where a player could have typed it.
fn chat_string(value: &[u8]) -> Result<String, String> {
    let text = utf8(value)?;
    if text.chars().any(|c| c.is_control() || c == '§') {
        return Err("a command or an insertion has no control characters and no `§`".to_owned());
    }
    Ok(text)
}

fn url(value: &[u8]) -> Result<String, String> {
    let url = utf8(value)?;
    let web = url.starts_with("https://") || url.starts_with("http://");
    if !web || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(format!("`{url}` is not an http or https address"));
    }
    Ok(url)
}

/// A name with its namespace, `minecraft` when none is written.
fn identifier(value: &[u8]) -> Result<String, String> {
    let name = utf8(value)?;
    let full = if name.contains(':') {
        name
    } else {
        format!("minecraft:{name}")
    };
    if !is_identifier(&full) {
        return Err(format!("`{full}` is not a `namespace:path`"));
    }
    Ok(full)
}

fn item(mut value: &[u8], known: KnownItem<'_>) -> Result<Hover, String> {
    let count = take(&mut value, 1)?[0];
    let id = identifier(value)?;
    if !(1..=MAX_COUNT).contains(&count) {
        return Err(format!("a hover shows 1 to {MAX_COUNT} items, not {count}"));
    }
    if !known(&id) {
        return Err(format!("there is no item `{id}`"));
    }
    Ok(Hover::Item { id, count })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One span with no colour and one part.
    fn part(tag: u8, value: &[u8]) -> Vec<u8> {
        let mut out = vec![EXTRAS, 0, 1, 0, 0, 0, b'x'];
        out.extend_from_slice(&u32::try_from(value.len() + 5).unwrap_or(0).to_le_bytes());
        out.push(tag);
        out.extend_from_slice(&u32::try_from(value.len()).unwrap_or(0).to_le_bytes());
        out.extend_from_slice(value);
        out
    }

    fn read_part(tag: u8, value: &[u8]) -> Result<Text, String> {
        Text::from_wire(&part(tag, value), &|id| id == "minecraft:stone")
    }

    #[test]
    fn a_part_that_the_client_cannot_read_is_refused() {
        assert!(read_part(3, b"https://example.org/a").is_ok());
        assert!(read_part(3, b"file:///etc/passwd").is_err());
        assert!(read_part(1, b"/say \xc2\xa7c").is_err());
        assert!(read_part(11, b"Bad Font").is_err());
        assert!(read_part(6, b"\x01stone").is_ok());
        assert!(read_part(6, b"\x01no_such_item").is_err());
        assert!(read_part(6, b"\x00stone").is_err());
        let click = |uses: u8, millis: u8, data: usize| {
            let head = [7, 0, 0, 0, uses, 0, millis, 0, 0, 0];
            read_part(13, &[&head[..], &vec![b'a'; data]].concat())
        };
        assert!(click(1, 1, MAX_CLICK_DATA).is_ok());
        assert!(click(0, 1, 0).is_err());
        assert!(click(1, 0, 0).is_err());
        assert!(click(1, 1, MAX_CLICK_DATA + 1).is_err());
        assert!(read_part(13, b"short").is_err());
        assert!(read_part(99, b"").is_err());
    }

    #[test]
    fn texts_nest_only_so_deep() {
        let mut bytes = Vec::new();
        for _ in 0..=MAX_DEPTH + 1 {
            bytes = part(5, &bytes);
        }
        assert!(Text::from_wire(&bytes, &|_| true).is_err());
    }
}
