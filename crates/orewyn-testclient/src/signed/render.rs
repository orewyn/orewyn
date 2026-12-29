//! A line of chat as the client decorates it, as markup.

use crate::protocol::generated::play::clientbound::{DisguisedChat, PlayerChat};
use crate::protocol::generated::types::{BoundChatType, ChatType, ChatTypeParameter};
use crate::protocol::{IdOr, Nbt};
use crate::tools::testclient::markup::markup;

pub(crate) fn player(packet: &PlayerChat) -> String {
    bound(&packet.chat_type, packet.body.content.as_str())
}

pub(crate) fn disguised(packet: &DisguisedChat) -> String {
    bound(&packet.chat_type, &markup(&packet.message))
}

fn bound(bound: &BoundChatType, content: &str) -> String {
    let name = markup(&bound.name);
    match &bound.chat_type {
        // The only registered type that is sent is `minecraft:chat`.
        IdOr::Id(_) => format!("<{name}> {content}"),
        IdOr::Inline(kind) => {
            let target = bound.target_name.as_ref().map(markup).unwrap_or_default();
            inline(kind, &name, content, &target)
        }
    }
}

/// The parameters put where the key of the decoration has `%s`. The colour of
/// the decoration shows before the content, unless it is in use already.
fn inline(kind: &ChatType, name: &str, content: &str, target: &str) -> String {
    let color = match &kind.chat.style {
        Nbt::Compound(style) => style.get("color").and_then(Nbt::as_str),
        _ => None,
    };
    let mut parameters = kind.chat.parameters.iter();
    let mut parts = kind.chat.translation_key.as_str().split("%s");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        match parameters.next() {
            Some(ChatTypeParameter::Sender) => out.push_str(name),
            Some(ChatTypeParameter::Target) => out.push_str(target),
            Some(ChatTypeParameter::Content) => {
                if let Some(tag) = color.map(|c| format!("[{c}]"))
                    && !out.contains(&tag)
                {
                    out.push_str(&tag);
                }
                out.push_str(content);
            }
            None => {}
        }
        out.push_str(part);
    }
    out
}
