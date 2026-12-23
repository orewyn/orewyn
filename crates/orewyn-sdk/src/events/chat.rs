//! `orewyn:player/chat`: a player's chat message, before anyone sees it.

use alloc::string::String;

use super::decisions::{Cancellable, FieldDef, Kind, Rule, decide_fn};
use super::{Decisions, Event, Raised, Value};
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
}

/// The fields of `orewyn:player/chat`.
pub const CHAT_FIELDS: &[FieldDef] = &[
    FieldDef {
        field: "cancel",
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    },
    FieldDef {
        field: "message",
        rule: Rule::Value,
        kinds: &[Kind::Override, Kind::Set],
    },
    FieldDef {
        field: "format",
        rule: Rule::Value,
        kinds: &[Kind::Override, Kind::Set],
    },
    FieldDef {
        field: "recipients",
        rule: Rule::SetOps,
        kinds: &[Kind::Add, Kind::Remove],
    },
];

impl Event for PlayerChat {
    const NAME: &'static str = "orewyn:player/chat";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerChat(p) => Some(p),
            _ => None,
        }
    }
}

impl Cancellable for PlayerChat {
    const FIELDS: &'static [FieldDef] = CHAT_FIELDS;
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
