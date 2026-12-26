//! A text component, from the value that it is written as.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn_shared::world::tag::{Compound, Tag};

use crate::error::Error;
use crate::text::{Click, Content, Extra, Hover, Span, Text, style};

/// How deep components nest, as the instance reads them.
const MAX_DEPTH: u8 = 16;

const STYLES: [(&str, u8); 5] = [
    ("bold", style::BOLD),
    ("italic", style::ITALIC),
    ("underlined", style::UNDERLINED),
    ("strikethrough", style::STRIKETHROUGH),
    ("obfuscated", style::OBFUSCATED),
];

/// What a part inherits from the one that it belongs to.
#[derive(Default, Clone)]
struct Inherited {
    color: Option<String>,
    style: u8,
    extra: Extra,
}

/// The text of a component: a string, a list or a compound.
pub(super) fn read(value: &Tag) -> Result<Text, Error> {
    let mut spans = Vec::new();
    part(value, &Inherited::default(), 0, &mut spans)?;
    Ok(Text(spans))
}

fn bad(why: &str) -> Error {
    Error::new(alloc::format!("not a text component: {why}"))
}

fn scalar(value: &Tag) -> Option<String> {
    Some(match value {
        Tag::String(v) => v.clone(),
        Tag::Byte(v) => v.to_string(),
        Tag::Short(v) => v.to_string(),
        Tag::Int(v) => v.to_string(),
        Tag::Long(v) => v.to_string(),
        Tag::Float(v) => v.to_string(),
        Tag::Double(v) => v.to_string(),
        _ => return None,
    })
}

fn span(text: String, content: Content, style: &Inherited, out: &mut Vec<Span>) {
    let extra = Extra {
        content,
        ..style.extra.clone()
    };
    out.push(Span {
        text,
        color: style.color.clone(),
        style: style.style,
        extra: (extra != Extra::default()).then(|| Box::new(extra)),
    });
}

/// Adds the spans of one part and gives what its siblings inherit.
fn part(value: &Tag, from: &Inherited, depth: u8, out: &mut Vec<Span>) -> Result<Inherited, Error> {
    if depth > MAX_DEPTH {
        return Err(bad("it nests too deep"));
    }
    match value {
        // The first part is the parent of the others.
        Tag::List(parts) => {
            let mut parts = parts.iter();
            let first = parts.next().ok_or_else(|| bad("an empty list"))?;
            let parent = part(first, from, depth + 1, out)?;
            for next in parts {
                part(next, &parent, depth + 1, out)?;
            }
            Ok(parent)
        }
        Tag::Compound(c) => compound(c, from, depth, out),
        other => {
            let words = scalar(other).ok_or_else(|| bad("a value of another kind"))?;
            span(words, Content::Literal, from, out);
            Ok(from.clone())
        }
    }
}

fn compound(
    c: &Compound,
    from: &Inherited,
    depth: u8,
    out: &mut Vec<Span>,
) -> Result<Inherited, Error> {
    // A plain item of a mixed list.
    if let Some(value) = c.get("") {
        return part(value, from, depth, out);
    }
    let own = styled(c, from, depth)?;
    let (words, content) = content(c, depth)?;
    span(words, content, &own, out);
    if let Some(extra) = c.get("extra") {
        let Tag::List(parts) = extra else {
            return Err(bad("`extra` is a list"));
        };
        for next in parts {
            part(next, &own, depth + 1, out)?;
        }
    }
    Ok(own)
}

fn string(c: &Compound, key: &str) -> Result<String, Error> {
    match c.get(key) {
        Some(Tag::String(v)) => Ok(v.clone()),
        _ => Err(bad(&alloc::format!("`{key}` is a string"))),
    }
}

/// The words of a compound and what kind they are.
fn content(c: &Compound, depth: u8) -> Result<(String, Content), Error> {
    if c.contains_key("text") {
        return Ok((string(c, "text")?, Content::Literal));
    }
    if c.contains_key("keybind") {
        return Ok((string(c, "keybind")?, Content::Keybind));
    }
    if !c.contains_key("translate") {
        // `selector`, `score` and `nbt` need the instance to fill them.
        return Err(bad("it needs `text`, `translate` or `keybind`"));
    }
    let with = match c.get("with") {
        None => Vec::new(),
        Some(Tag::List(list)) => list
            .iter()
            .map(|argument| {
                let mut spans = Vec::new();
                part(argument, &Inherited::default(), depth + 1, &mut spans)?;
                Ok::<_, Error>(Text(spans))
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(bad("`with` is a list")),
    };
    Ok((string(c, "translate")?, Content::Translate(with)))
}

/// The style of a compound over what it inherits.
fn styled(c: &Compound, from: &Inherited, depth: u8) -> Result<Inherited, Error> {
    let mut own = from.clone();
    if c.contains_key("color") {
        own.color = Some(string(c, "color")?);
    }
    for (name, bit) in STYLES {
        match c.get(name) {
            None => {}
            Some(Tag::Byte(0)) => own.style &= !bit,
            Some(Tag::Byte(_)) => own.style |= bit,
            Some(_) => return Err(bad(&alloc::format!("`{name}` is true or false"))),
        }
    }
    if c.contains_key("insertion") {
        own.extra.insertion = Some(string(c, "insertion")?);
    }
    if c.contains_key("font") {
        own.extra.font = Some(string(c, "font")?);
    }
    match c.get("shadow_color") {
        None => {}
        Some(Tag::Int(v)) => own.extra.shadow = Some(v.cast_unsigned()),
        Some(_) => return Err(bad("`shadow_color` is a whole number")),
    }
    if let Some(Tag::Compound(event)) = c.get("click_event") {
        own.extra.click = Some(click(event)?);
    }
    if let Some(Tag::Compound(event)) = c.get("hover_event") {
        own.extra.hover = Some(hover(event, depth)?);
    }
    Ok(own)
}

fn click(event: &Compound) -> Result<Click, Error> {
    Ok(match string(event, "action")?.as_str() {
        "run_command" => Click::Run(string(event, "command")?),
        "suggest_command" => Click::Suggest(string(event, "command")?),
        "open_url" => Click::Url(string(event, "url")?),
        "copy_to_clipboard" => Click::Copy(string(event, "value")?),
        other => return Err(bad(&alloc::format!("the click `{other}` is not read"))),
    })
}

fn hover(event: &Compound, depth: u8) -> Result<Hover, Error> {
    Ok(match string(event, "action")?.as_str() {
        "show_text" => {
            let mut spans = Vec::new();
            let value = event.get("value").ok_or_else(|| bad("no `value`"))?;
            part(value, &Inherited::default(), depth + 1, &mut spans)?;
            Hover::Text(Text(spans))
        }
        "show_item" => {
            let count = match event.get("count") {
                Some(Tag::Int(v)) => u8::try_from(*v).map_err(|_| bad("a count"))?,
                _ => 1,
            };
            Hover::Item {
                id: string(event, "id")?,
                count,
            }
        }
        other => return Err(bad(&alloc::format!("the hover `{other}` is not read"))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map<const N: usize>(entries: [(&str, Tag); N]) -> Tag {
        Tag::Compound(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    #[test]
    fn a_list_inherits_from_its_first_part() {
        let first = map([("text", Tag::String("a".into())), ("bold", Tag::Byte(1))]);
        let text = read(&Tag::List(alloc::vec![first, Tag::String("b".into())]));
        let text = text.unwrap_or_default();
        assert_eq!(text, Text::plain("a").bold().then(Text::plain("b").bold()));
        assert!(read(&map([("selector", Tag::String("@a".into()))])).is_err());
    }
}
