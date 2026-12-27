//! Neutral text as the network carries it.

use crate::model::{PluginClick, Text};
use crate::protocol::{Nbt, NbtCompound, NbtList, TextComponent};

use super::setup;
use crate::edge::error::EdgeError;
use crate::edge::states::message_clicks::{CLICK_ID, CLICK_TOKEN};

/// A neutral text as a network text component: one span is a compound,
/// more are the `extra` list of an empty compound.
pub(crate) fn component(text: &Text) -> Result<TextComponent, EdgeError> {
    TextComponent::from_nbt(node(text)?).map_err(|e| setup(&e))
}

pub(crate) fn node(text: &Text) -> Result<Nbt, EdgeError> {
    text.to_component(&plugin_click).map_err(|e| setup(&e))
}

/// The click of a plugin, as the number that the edge offered it under.
fn plugin_click(click: &PluginClick) -> Option<Nbt> {
    // Only a message that the edge offered it in has a click.
    if click.token == 0 {
        return None;
    }
    let payload = NbtCompound::default().with(CLICK_TOKEN, Nbt::Long(click.token));
    let fields = NbtCompound::default()
        .with("id", Nbt::String(CLICK_ID.into()))
        .with("payload", Nbt::Compound(payload))
        .with("action", Nbt::String("custom".into()));
    Some(Nbt::Compound(fields))
}

/// A message of the management protocol: its translation key, else its text.
pub(crate) fn translatable(message: &crate::model::Message) -> Result<TextComponent, EdgeError> {
    let Some(key) = &message.translatable else {
        let literal = message.literal.clone().unwrap_or_default();
        return component(&Text::plain(literal));
    };
    let mut nbt = NbtCompound::default().with("translate", Nbt::String(key.clone()));
    if !message.translatable_params.is_empty() {
        let params = message.translatable_params.iter().cloned();
        let with = NbtList::new(params.map(Nbt::String).collect()).map_err(|e| setup(&e))?;
        nbt.insert("with", Nbt::List(with));
    }
    TextComponent::from_nbt(Nbt::Compound(nbt)).map_err(|e| setup(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Span;

    #[test]
    fn what_a_client_cannot_read_is_not_sent() {
        let sent = |spans| format!("{:?}", component(&Text { spans }));
        assert!(!sent(Vec::new()).contains("extra"));
        let colored = |color: &str| {
            sent(vec![Span {
                color: Some(color.to_owned()),
                ..Span::default()
            }])
        };
        assert!(!colored("orange").contains("orange"));
        assert!(colored("gold").contains("gold"));
        assert!(colored("#ffaa00").contains("#ffaa00"));
    }
}
