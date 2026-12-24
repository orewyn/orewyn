//! Neutral text as the network carries it.

use crate::model::Text;
use crate::protocol::{Nbt, NbtCompound, TextComponent};

use super::setup;
use crate::edge::error::EdgeError;

/// A neutral text as a network text component: one span is a compound,
/// more are the `extra` list of an empty compound.
pub(crate) fn component(text: &Text) -> Result<TextComponent, EdgeError> {
    fn span(s: &crate::model::Span) -> Nbt {
        let mut c = NbtCompound::default().with("text", Nbt::String(s.text.clone()));
        if let Some(color) = &s.color {
            c.insert("color", Nbt::String(color.clone()));
        }
        for (name, bit) in [
            ("bold", crate::model::Style::BOLD),
            ("italic", crate::model::Style::ITALIC),
            ("underlined", crate::model::Style::UNDERLINED),
            ("strikethrough", crate::model::Style::STRIKETHROUGH),
            ("obfuscated", crate::model::Style::OBFUSCATED),
        ] {
            if s.style.has(bit) {
                c.insert(name, Nbt::Byte(1));
            }
        }
        if let Some(s) = &s.suggests {
            let action = |action: &str, key: &str, value: Nbt| {
                let c = NbtCompound::default().with("action", Nbt::String(action.to_owned()));
                Nbt::Compound(c.with(key, value))
            };
            let command = Nbt::String(s.command.clone());
            c.insert("click_event", action("suggest_command", "command", command));
            let hint = NbtCompound::default().with("translate", Nbt::String(s.hint.clone()));
            c.insert(
                "hover_event",
                action("show_text", "value", Nbt::Compound(hint)),
            );
        }
        Nbt::Compound(c)
    }
    let nbt = match text.spans.as_slice() {
        [one] => span(one),
        spans => {
            let list = crate::protocol::NbtList::new(spans.iter().map(span).collect())
                .map_err(|e| setup(&e))?;
            Nbt::Compound(
                NbtCompound::default()
                    .with("text", Nbt::String(String::new()))
                    .with("extra", Nbt::List(list)),
            )
        }
    };
    TextComponent::from_nbt(nbt).map_err(|e| setup(&e))
}
