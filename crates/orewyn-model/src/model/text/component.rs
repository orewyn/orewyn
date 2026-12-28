//! A text component as vanilla's commands take it: a string, a list or a compound,
//! read from its NBT ([ADR-0496](../../../../../docs/adr/ADR-0496-message-and-sound-commands.md)).

mod events;
mod write;

use events::{click, hover};

use super::{Content, Extra, KnownItem, Span, Style, Text, wire};
use crate::wire::{Nbt, NbtCompound, snbt};

/// How deep components nest.
const MAX_DEPTH: u8 = 16;

/// The component key of each style flag.
const FLAGS: [(&str, u8); 5] = [
    ("bold", Style::BOLD),
    ("italic", Style::ITALIC),
    ("underlined", Style::UNDERLINED),
    ("strikethrough", Style::STRIKETHROUGH),
    ("obfuscated", Style::OBFUSCATED),
];

/// What a part inherits from the one it belongs to.
#[derive(Default, Clone)]
struct Inherited {
    color: Option<String>,
    style: Style,
    extra: Extra,
}

impl Text {
    /// Reads a component as it is typed after a command.
    ///
    /// # Errors
    ///
    /// As [`Self::from_component`], or a text that is no component.
    pub fn from_typed(typed: &str, known: KnownItem<'_>) -> Result<Self, String> {
        // The reader takes a compound, so the component goes in as its only value.
        let held = snbt::parse(&format!("{{v:{typed}}}")).ok();
        let held = held.filter(|c| c.len() == 1);
        let nbt = held.as_ref().and_then(|c| c.get("v"));
        let nbt = nbt.ok_or_else(|| format!("Invalid text component: {typed}"))?;
        Self::from_component(nbt, known)
    }

    /// Reads a component.
    ///
    /// # Errors
    ///
    /// What the sender is told: a part that is wrong, or that orewyn does not read.
    pub fn from_component(nbt: &Nbt, known: KnownItem<'_>) -> Result<Self, String> {
        let mut spans = Vec::new();
        read(nbt, &Inherited::default(), known, 0, &mut spans)?;
        Ok(Self { spans })
    }
}

fn read(
    nbt: &Nbt,
    from: &Inherited,
    known: KnownItem<'_>,
    depth: u8,
    out: &mut Vec<Span>,
) -> Result<Inherited, String> {
    if depth > MAX_DEPTH {
        return Err(format!("Components nest at most {MAX_DEPTH} deep"));
    }
    match nbt {
        Nbt::String(text) => {
            out.push(span(text.clone(), Content::Literal, from));
            Ok(from.clone())
        }
        // The first part is the parent of the others.
        Nbt::List(list) => {
            let mut parts = list.items().iter();
            let first = parts.next().ok_or("A list of components is empty")?;
            let parent = read(first, from, known, depth + 1, out)?;
            for part in parts {
                read(part, &parent, known, depth + 1, out)?;
            }
            Ok(parent)
        }
        Nbt::Compound(c) => compound(c, from, known, depth, out),
        number => {
            let text = scalar(number).ok_or("Not a text component")?;
            out.push(span(text, Content::Literal, from));
            Ok(from.clone())
        }
    }
}

fn compound(
    c: &NbtCompound,
    from: &Inherited,
    known: KnownItem<'_>,
    depth: u8,
    out: &mut Vec<Span>,
) -> Result<Inherited, String> {
    // A plain item of a mixed list.
    if let Some(value) = c.get("") {
        return read(value, from, known, depth, out);
    }
    let own = style(c, from, known, depth)?;
    let (text, content) = content(c, known, depth)?;
    out.push(span(text, content, &own));
    if let Some(extra) = c.get("extra") {
        let Nbt::List(list) = extra else {
            return Err("`extra` is a list".to_owned());
        };
        for part in list.items() {
            read(part, &own, known, depth + 1, out)?;
        }
    }
    Ok(own)
}

fn span(text: String, content: Content, style: &Inherited) -> Span {
    let extra = Extra {
        content,
        ..style.extra.clone()
    };
    Span {
        text,
        color: style.color.clone(),
        style: style.style,
        extra: (extra != Extra::default()).then(|| Box::new(extra)),
    }
}

fn scalar(nbt: &Nbt) -> Option<String> {
    Some(match nbt {
        Nbt::Byte(v) => v.to_string(),
        Nbt::Short(v) => v.to_string(),
        Nbt::Int(v) => v.to_string(),
        Nbt::Long(v) => v.to_string(),
        Nbt::Float(v) => v.to_string(),
        Nbt::Double(v) => v.to_string(),
        _ => return None,
    })
}

fn string<'a>(c: &'a NbtCompound, key: &str) -> Result<&'a str, String> {
    let value = c.get(key).and_then(Nbt::as_str);
    value.ok_or_else(|| format!("`{key}` is a string"))
}

/// The words of a compound and what kind they are.
fn content(c: &NbtCompound, known: KnownItem<'_>, depth: u8) -> Result<(String, Content), String> {
    if c.get("text").is_some() {
        return Ok((string(c, "text")?.to_owned(), Content::Literal));
    }
    if c.get("keybind").is_some() {
        return Ok((string(c, "keybind")?.to_owned(), Content::Keybind));
    }
    if c.get("translate").is_some() {
        let with = match c.get("with") {
            None => Vec::new(),
            Some(Nbt::List(list)) => {
                let argument = |nbt| {
                    let mut spans = Vec::new();
                    read(nbt, &Inherited::default(), known, depth + 1, &mut spans)?;
                    Ok::<_, String>(Text { spans })
                };
                list.items()
                    .iter()
                    .map(argument)
                    .collect::<Result<_, _>>()?
            }
            Some(_) => return Err("`with` is a list".to_owned()),
        };
        return Ok((string(c, "translate")?.to_owned(), Content::Translate(with)));
    }
    if let Some(kind) = ["selector", "score", "nbt"]
        .iter()
        .find(|k| c.get(k).is_some())
    {
        return Err(format!("`{kind}` components are not read yet"));
    }
    Err("A component needs `text`, `translate` or `keybind`".to_owned())
}

/// The style of a compound over what it inherits.
fn style(
    c: &NbtCompound,
    from: &Inherited,
    known: KnownItem<'_>,
    depth: u8,
) -> Result<Inherited, String> {
    let mut own = from.clone();
    if c.get("color").is_some() {
        let color = string(c, "color")?;
        if !is_color(color) {
            return Err(format!("Unknown color `{color}`"));
        }
        own.color = Some(color.to_owned());
    }
    for (name, bit) in FLAGS {
        match c.get(name) {
            None => {}
            Some(Nbt::Byte(0)) => own.style.0 &= !bit,
            Some(Nbt::Byte(_)) => own.style.0 |= bit,
            Some(_) => return Err(format!("`{name}` is true or false")),
        }
    }
    if c.get("insertion").is_some() {
        let insertion = wire::chat_string(string(c, "insertion")?.as_bytes())?;
        own.extra.insertion = Some(insertion);
    }
    if c.get("font").is_some() {
        own.extra.font = Some(wire::identifier(string(c, "font")?.as_bytes())?);
    }
    match c.get("shadow_color") {
        None => {}
        Some(Nbt::Int(argb)) => own.extra.shadow = Some(argb.cast_unsigned()),
        Some(_) => return Err("`shadow_color` is a whole number".to_owned()),
    }
    if let Some(event) = c.get("click_event") {
        own.extra.click = Some(click(event)?);
    }
    if let Some(event) = c.get("hover_event") {
        own.extra.hover = Some(hover(event, known, depth)?);
    }
    Ok(own)
}

/// A chat color name or `#rrggbb`.
fn is_color(color: &str) -> bool {
    let hex = |h: &str| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit());
    crate::model::TEAM_COLORS.contains(&color) || color.strip_prefix('#').is_some_and(hex)
}
