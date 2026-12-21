//! The player events: login and join.

use alloc::string::String;

use super::decisions::{FieldDef, Kind, Rule, decide_fn};
use super::{Decisions, Event, Raised, Step, Value};
use crate::handles::PlayerHandle;
use crate::text::Text;

/// `loam:player/login`: raised after the session check and before login success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerLogin {
    /// The player's UUID, as text.
    pub uuid: String,
    /// The player's name.
    pub name: String,
    /// The protocol of the client.
    pub client_protocol: i32,
    /// The host name that the client typed.
    pub host: String,
    /// The port that the client typed.
    pub port: u16,
    /// The client's address.
    pub remote_ip: String,
    /// Players online or logging in, before this login.
    pub online: u32,
    /// The player limit.
    pub max: u32,
}

/// `loam:player/join`: raised when the player enters play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerJoin {
    /// The player.
    pub player: PlayerHandle,
    /// The player's UUID, as text.
    pub uuid: String,
    /// The player's name.
    pub name: String,
}

/// The fields of `loam:player/login`.
pub const LOGIN_FIELDS: &[FieldDef] = &[
    FieldDef {
        field: "cancel",
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    },
    FieldDef {
        field: "reason",
        rule: Rule::Value,
        kinds: &[Kind::Override, Kind::Set],
    },
];

/// The fields of `loam:player/join`.
pub const JOIN_FIELDS: &[FieldDef] = &[
    FieldDef {
        field: "tab-header",
        rule: Rule::Pipeline,
        kinds: &[Kind::Transform],
    },
    FieldDef {
        field: "tab-footer",
        rule: Rule::Pipeline,
        kinds: &[Kind::Transform],
    },
];

impl Event for PlayerLogin {
    const NAME: &'static str = "loam:player/login";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerLogin(p) => Some(p),
            _ => None,
        }
    }
}

impl Event for PlayerJoin {
    const NAME: &'static str = "loam:player/join";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerJoin(p) => Some(p),
            _ => None,
        }
    }
}

impl Decisions<PlayerLogin> {
    decide_fn!(
        /// Refuses the login. Any Cancel wins, unless an admin allows it.
        cancel, LOGIN_FIELDS, "cancel", Cancel);
    decide_fn!(
        /// Allows the login against a Cancel. Only the admin band may.
        allow, LOGIN_FIELDS, "cancel", Allow);
    decide_fn!(
        /// Sets the text that a refused player reads.
        set_reason, LOGIN_FIELDS, "reason", into Set(impl Into<Text>) => Value::Text);
    decide_fn!(
        /// Sets the refusal text at override rank.
        override_reason, LOGIN_FIELDS, "reason", into Override(impl Into<Text>) => Value::Text);
}

impl Decisions<PlayerJoin> {
    decide_fn!(
        /// Adds a step to the text above the player list.
        transform_tab_header, JOIN_FIELDS, "tab-header", Transform(Step));
    decide_fn!(
        /// Adds a step to the text below the player list.
        transform_tab_footer, JOIN_FIELDS, "tab-footer", Transform(Step));
}
