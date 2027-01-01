//! `orewyn:player/chat`: a player's chat message, before anyone sees it.

use super::decl::{CANCEL, REASON, TEXT, event, set_ops, value};
use alloc::string::String;

use super::decisions::{FieldDef, decide_fn};
use super::{Decisions, Value};
use crate::handles::PlayerHandle;
use crate::text::Text;

/// `orewyn:player/chat`: a player sent a chat message. A cancel shows it to
/// nobody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerChat {
    /// Who wrote it.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The message as typed. It is plain text, never markup.
    pub message: String,
    /// Whether the player signed it and the signature holds. A message that a
    /// plugin replaces goes out without the signature.
    pub signed: bool,
    /// Names the message.
    pub id: String,
}

/// The fields of `orewyn:player/chat`.
pub const CHAT_FIELDS: &[FieldDef] = &[
    CANCEL,
    REASON,
    value("message", TEXT),
    value("format", TEXT),
    set_ops("recipients"),
];

event! {
    PlayerChat => "orewyn:player/chat", CHAT_FIELDS;
}

impl Decisions<PlayerChat> {
    decide_fn!(
        /// Changes what the player wrote.
        set_message, CHAT_FIELDS, "message", into Set(impl Into<String>) => Value::Str
    );
    decide_fn!(
        /// Changes the whole line: `{name}` and `{message}` in the text are
        /// filled in. The default is `<{name}> {message}`.
        set_format, CHAT_FIELDS, "format", value Set(Text) => Value::Text
    );
    decide_fn!(
        /// Shows the message to this player too.
        add_recipient, CHAT_FIELDS, "recipients", value Add(PlayerHandle) => Value::Player
    );
    decide_fn!(
        /// Hides the message from this player.
        remove_recipient, CHAT_FIELDS, "recipients", value Remove(PlayerHandle) => Value::Player
    );
}
