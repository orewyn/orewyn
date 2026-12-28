//! A text as a component in NBT, as the network and vanilla's saved files carry it.

use super::is_color;
use crate::model::text::{Click, Content, Extra, Hover, PluginClick, Span, Style, Text};
use crate::wire::{MixedListError, Nbt, NbtCompound, NbtList};

/// How a click that tells a plugin is written; `None` leaves it out.
type PluginEvent<'a> = &'a dyn Fn(&PluginClick) -> Option<Nbt>;

impl Text {
    /// The component: one span is a compound, more are the `extra` list of an empty
    /// compound. `plugin` writes the clicks that tell a plugin.
    ///
    /// # Errors
    ///
    /// A list of components that NBT cannot hold.
    pub fn to_component(&self, plugin: PluginEvent<'_>) -> Result<Nbt, MixedListError> {
        Ok(match self.spans.as_slice() {
            // The client refuses an empty `extra` list.
            [] => Nbt::Compound(NbtCompound::default().with("text", string(""))),
            [one] => span(one, plugin)?,
            spans => {
                let spans = spans.iter().map(|s| span(s, plugin));
                let empty = NbtCompound::default().with("text", string(""));
                Nbt::Compound(empty.with("extra", list(spans.collect::<Result<_, _>>()?)?))
            }
        })
    }
}

fn string(value: impl Into<String>) -> Nbt {
    Nbt::String(value.into())
}

fn list(items: Vec<Nbt>) -> Result<Nbt, MixedListError> {
    NbtList::new(items).map(Nbt::List)
}

fn span(s: &Span, plugin: PluginEvent<'_>) -> Result<Nbt, MixedListError> {
    let extra = s.extra.as_deref();
    let mut c = match extra.map(|e| &e.content) {
        Some(Content::Translate(args)) => {
            let mut c = NbtCompound::default().with("translate", string(&s.text));
            if !args.is_empty() {
                let args = args.iter().map(|a| a.to_component(plugin));
                c.insert("with", list(args.collect::<Result<_, _>>()?)?);
            }
            c
        }
        Some(Content::Keybind) => NbtCompound::default().with("keybind", string(&s.text)),
        Some(Content::Literal) | None => NbtCompound::default().with("text", string(&s.text)),
    };
    // The client leaves on a colour it does not know.
    if let Some(color) = s.color.as_deref().filter(|c| is_color(c)) {
        c.insert("color", string(color));
    }
    for (name, bit) in [
        ("bold", Style::BOLD),
        ("italic", Style::ITALIC),
        ("underlined", Style::UNDERLINED),
        ("strikethrough", Style::STRIKETHROUGH),
        ("obfuscated", Style::OBFUSCATED),
    ] {
        if s.style.has(bit) {
            c.insert(name, Nbt::Byte(1));
        }
    }
    if let Some(extra) = extra {
        parts(&mut c, extra, plugin)?;
    }
    Ok(Nbt::Compound(c))
}

fn action(action: &str, fields: NbtCompound) -> Nbt {
    Nbt::Compound(fields.with("action", string(action)))
}

fn click_event(click: &Click, plugin: PluginEvent<'_>) -> Option<Nbt> {
    let (name, key, value) = match click {
        Click::Run(v) => ("run_command", "command", v),
        Click::Suggest(v) => ("suggest_command", "command", v),
        Click::Url(v) => ("open_url", "url", v),
        Click::Copy(v) => ("copy_to_clipboard", "value", v),
        Click::Plugin(p) => return plugin(p),
    };
    let fields = NbtCompound::default().with(key, string(value));
    Some(action(name, fields))
}

/// The click, the hover, the insertion, the font and the shadow colour.
fn parts(
    c: &mut NbtCompound,
    extra: &Extra,
    plugin: PluginEvent<'_>,
) -> Result<(), MixedListError> {
    let one = |key: &str, value: Nbt| NbtCompound::default().with(key, value);
    if let Some(event) = extra.click.as_ref().and_then(|k| click_event(k, plugin)) {
        c.insert("click_event", event);
    }
    if let Some(hover) = &extra.hover {
        let event = match hover {
            Hover::Text(text) => action("show_text", one("value", text.to_component(plugin)?)),
            Hover::Item { id, count } => {
                let item = one("id", string(id)).with("count", Nbt::Int(i32::from(*count)));
                action("show_item", item)
            }
        };
        c.insert("hover_event", event);
    }
    if let Some(insertion) = &extra.insertion {
        c.insert("insertion", string(insertion));
    }
    if let Some(font) = &extra.font {
        c.insert("font", string(font));
    }
    if let Some(shadow) = extra.shadow {
        c.insert("shadow_color", Nbt::Int(shadow.cast_signed()));
    }
    Ok(())
}
