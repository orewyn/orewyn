//! A line of chat as the client decorates it, as markup.

use crate::protocol::generated::play::clientbound::{DisguisedChat, PlayerChat};
use crate::protocol::generated::types::{BoundChatType, ChatType, ChatTypeParameter};
use crate::protocol::{IdOr, Nbt};
use crate::tools::testclient::markup::markup;

pub(crate) fn player(types: &[String], packet: &PlayerChat) -> String {
    bound(types, &packet.chat_type, packet.body.content.as_str())
}

pub(crate) fn disguised(types: &[String], packet: &DisguisedChat) -> String {
    bound(types, &packet.chat_type, &markup(&packet.message))
}

/// `types` are the IDs of the `minecraft:chat_type` registry.
fn bound(types: &[String], bound: &BoundChatType, content: &str) -> String {
    let name = markup(&bound.name);
    let target = bound.target_name.as_ref().map(markup).unwrap_or_default();
    match &bound.chat_type {
        IdOr::Id(id) => {
            let id = usize::try_from(*id).ok().and_then(|id| types.get(id));
            registered(id.map_or("", String::as_str), &name, content, &target)
        }
        IdOr::Inline(kind) => inline(kind, &name, content, &target),
    }
}

/// A registered chat type, in the English of the vanilla client.
fn registered(id: &str, name: &str, content: &str, target: &str) -> String {
    match id {
        "minecraft:say_command" => format!("[{name}] {content}"),
        "minecraft:emote_command" => format!("* {name} {content}"),
        "minecraft:msg_command_incoming" => format!("{name} whispers to you: {content}"),
        "minecraft:msg_command_outgoing" => format!("You whisper to {target}: {content}"),
        "minecraft:team_msg_command_incoming" => format!("{target} <{name}> {content}"),
        "minecraft:team_msg_command_outgoing" => format!("-> {target} <{name}> {content}"),
        _ => format!("<{name}> {content}"),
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
