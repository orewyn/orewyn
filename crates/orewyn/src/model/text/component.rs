//! A text component as vanilla's commands take it: a string, a list or a compound,
//! read from its NBT ([ADR i1249](../../../../../docs/adr/i1249-message-and-sound-commands.md)).

use super::{Click, Content, Extra, Hover, KnownItem, Span, Style, Text, wire};
use crate::wire::{Nbt, NbtCompound};

/// How deep components nest.
const MAX_DEPTH: u8 = 16;

/// What a part inherits from the one it belongs to.
#[derive(Default, Clone)]
struct Inherited {
    color: Option<String>,
    style: Style,
    extra: Extra,
}

impl Text {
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
    for (name, bit) in [
        ("bold", Style::BOLD),
        ("italic", Style::ITALIC),
        ("underlined", Style::UNDERLINED),
        ("strikethrough", Style::STRIKETHROUGH),
        ("obfuscated", Style::OBFUSCATED),
    ] {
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

fn click(event: &Nbt) -> Result<Click, String> {
    let c = event.as_compound().ok_or("`click_event` is a compound")?;
    let text = |key| string(c, key).map(str::as_bytes);
    Ok(match string(c, "action")? {
        "run_command" => Click::Run(wire::chat_string(text("command")?)?),
        "suggest_command" => Click::Suggest(wire::chat_string(text("command")?)?),
        "open_url" => Click::Url(wire::url(text("url")?)?),
        "copy_to_clipboard" => Click::Copy(string(c, "value")?.to_owned()),
        other => return Err(format!("The click action `{other}` is not read yet")),
    })
}

fn hover(event: &Nbt, known: KnownItem<'_>, depth: u8) -> Result<Hover, String> {
    let c = event.as_compound().ok_or("`hover_event` is a compound")?;
    Ok(match string(c, "action")? {
        "show_text" => {
            let value = c.get("value").ok_or("`show_text` needs a `value`")?;
            let mut spans = Vec::new();
            read(value, &Inherited::default(), known, depth + 1, &mut spans)?;
            Hover::Text(Text { spans })
        }
        "show_item" => {
            let count = match c.get("count") {
                None => 1,
                Some(Nbt::Byte(n)) => i32::from(*n),
                Some(Nbt::Int(n)) => *n,
                Some(_) => return Err("`count` is a whole number".to_owned()),
            };
            let count = u8::try_from(count).map_err(|_| "Too many items to show")?;
            wire::item(&[&[count], string(c, "id")?.as_bytes()].concat(), known)?
        }
        other => return Err(format!("The hover action `{other}` is not read yet")),
    })
}
