//! The packet parts of a chat message.

use orewyn_model::clock::Clock;
use std::time::UNIX_EPOCH;

use crate::model::{ChatForm, CommandMessage, SignedChat, Span, Text};
use crate::net::auth::chat::{Signature, SignatureCache};
use crate::protocol::generated::types::{
    BoundChatType, ChatType, ChatTypeDecoration, ChatTypeParameter, MessageSignature,
    PackedSignature, SignedMessageBody,
};
use crate::protocol::{
    BoundedString, IdOr, Nbt, NbtCompound, NbtList, PrefixedVec, TextComponent, VarInt,
};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::states::control::Control;
use crate::edge::states::world::{component, node, setup};

/// A signed message with its signatures at their size.
pub(super) struct Signed<'a> {
    pub own: Signature,
    pub last_seen: Vec<Signature>,
    chat: &'a SignedChat,
}

impl<'a> Signed<'a> {
    pub(super) fn of(chat: &'a SignedChat) -> Result<Self, EdgeError> {
        let sized = |bytes: &Vec<u8>| Signature::try_from(bytes.as_slice()).map_err(|_| short());
        Ok(Self {
            own: sized(&chat.signature)?,
            last_seen: chat.last_seen.iter().map(sized).collect::<Result<_, _>>()?,
            chat,
        })
    }

    pub(super) fn signature(&self) -> MessageSignature {
        MessageSignature { bytes: self.own }
    }
}

fn short() -> EdgeError {
    EdgeError::Setup("a chat signature of the wrong length".into())
}

fn too_long<E>(_: E) -> EdgeError {
    EdgeError::Setup("a chat message over its limit".into())
}

/// The body of a `player_chat`, with the signatures that the client holds as
/// their places in its cache.
pub(super) fn body(
    cache: &SignatureCache,
    content: &str,
    signed: Option<&Signed<'_>>,
    clock: &dyn Clock,
) -> Result<SignedMessageBody, EdgeError> {
    let pack = |signature: &Signature| match cache.pack(signature) {
        Some(at) => PackedSignature::Cached {
            index_plus_one: VarInt(i32::try_from(at).map_or(0, |at| at.saturating_add(1))),
        },
        None => PackedSignature::Full {
            signature: MessageSignature { bytes: *signature },
        },
    };
    let last_seen = signed.map(|s| s.last_seen.iter().map(pack).collect());
    let (timestamp, salt) =
        signed.map_or_else(|| (now(clock), 0), |s| (s.chat.timestamp, s.chat.salt));
    Ok(SignedMessageBody {
        content: BoundedString::new(content.to_owned()).map_err(too_long)?,
        timestamp,
        salt,
        last_seen: PrefixedVec::new(last_seen.unwrap_or_default()).map_err(too_long)?,
    })
}

fn now(clock: &dyn Clock) -> i64 {
    let since = clock.wall().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// The chat type of a line of a player, with the names it shows.
pub(super) fn bound_type(
    ctx: &EdgeContext,
    control: &mut Control,
    form: ChatForm,
) -> Result<BoundChatType, EdgeError> {
    match form {
        ChatForm::Vanilla { name } => Ok(BoundChatType {
            chat_type: IdOr::Id(ctx.chat_type),
            name: component(&Text::plain(name))?,
            target_name: None,
        }),
        ChatForm::Custom {
            mut before,
            mut after,
            style,
        } => {
            let now = ctx.clock.now();
            control.message_clicks.offer(&mut before, now);
            control.message_clicks.offer(&mut after, now);
            let parameters = [
                ChatTypeParameter::Sender,
                ChatTypeParameter::Content,
                ChatTypeParameter::Target,
            ];
            let style = decoration_style(style)?;
            Ok(BoundChatType {
                chat_type: inline("%s%s%s", &parameters, &style)?,
                name: unstyled(node(&before)?, &style)?,
                target_name: Some(unstyled(node(&after)?, &style)?),
            })
        }
    }
}

/// The chat type of a message of a command, with the names it shows.
pub(super) fn command_type(
    ctx: &EdgeContext,
    command: &CommandMessage,
) -> Result<BoundChatType, EdgeError> {
    let id = ctx.command_types.get(command.kind as usize);
    let target = command.target.as_ref().map(component).transpose()?;
    Ok(BoundChatType {
        chat_type: IdOr::Id(id.copied().unwrap_or(ctx.chat_type)),
        name: component(&command.name)?,
        target_name: target,
    })
}

/// A chat type that shows its content alone, for a line that is whole already.
pub(super) fn plain_type() -> Result<BoundChatType, EdgeError> {
    let style = Nbt::Compound(NbtCompound::default());
    Ok(BoundChatType {
        chat_type: inline("%s", &[ChatTypeParameter::Content], &style)?,
        name: component(&Text::default())?,
        target_name: None,
    })
}

/// A part around the message. The style of a decoration is that of the whole
/// line, so what it sets is set back to the default on the other parts.
fn unstyled(part: Nbt, style: &Nbt) -> Result<TextComponent, EdgeError> {
    let mut outer = NbtCompound::default().with("text", Nbt::String(String::new()));
    let mut set = false;
    for key in [
        "color",
        "bold",
        "italic",
        "underlined",
        "strikethrough",
        "obfuscated",
    ] {
        let Nbt::Compound(style) = style else { break };
        if style.get(key).is_some() {
            let default = match key {
                "color" => Nbt::String("white".to_owned()),
                _ => Nbt::Byte(0),
            };
            outer.insert(key, default);
            set = true;
        }
    }
    let part = if set {
        let extra = NbtList::new(vec![part]).map_err(|e| setup(&e))?;
        Nbt::Compound(outer.with("extra", Nbt::List(extra)))
    } else {
        part
    };
    TextComponent::from_nbt(part).map_err(|e| setup(&e))
}

/// The colour and flags of a span, as the style of a decoration.
fn decoration_style(span: Span) -> Result<Nbt, EdgeError> {
    let nbt = node(&Text { spans: vec![span] })?;
    let mut style = match nbt {
        Nbt::Compound(style) => style,
        _ => NbtCompound::default(),
    };
    style.remove("text");
    Ok(Nbt::Compound(style))
}

fn inline(
    key: &str,
    parameters: &[ChatTypeParameter],
    style: &Nbt,
) -> Result<IdOr<ChatType>, EdgeError> {
    let decoration = || -> Result<ChatTypeDecoration, EdgeError> {
        Ok(ChatTypeDecoration {
            translation_key: BoundedString::new(key.to_owned()).map_err(too_long)?,
            parameters: PrefixedVec::new(parameters.to_vec()).map_err(too_long)?,
            style: style.clone(),
        })
    };
    Ok(IdOr::Inline(ChatType {
        chat: decoration()?,
        narration: decoration()?,
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::{decoration_style, node, unstyled};
    use crate::model::{Span, Text};

    #[test]
    fn the_style_of_the_message_does_not_spread_to_the_name() {
        let message = Span {
            color: Some("gray".to_owned()),
            ..Span::default()
        };
        let style = decoration_style(message).unwrap();
        let name = unstyled(node(&Text::plain("Ann")).unwrap(), &style).unwrap();
        assert!(format!("{name:?}").contains("white"), "{name:?}");
    }
}
