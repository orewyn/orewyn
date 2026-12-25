//! The player events: login, join and what a client does in play.

use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::{Cancellable, FieldDef, Kind, Rule, decide_fn};
use super::{Decisions, Event, Raised, Step};
use crate::handles::PlayerHandle;

/// `orewyn:player/login`: raised after the session check and before login success.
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
    /// The cookies that `cookies` in the manifests asks for and the client
    /// has, by name.
    pub cookies: Vec<(String, Vec<u8>)>,
}

impl PlayerLogin {
    /// The cookie of this name. The client says what it holds: check a
    /// signature before you believe it.
    #[must_use]
    pub fn cookie(&self, key: &str) -> Option<&[u8]> {
        self.cookies
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, data)| data.as_slice())
    }
}

/// `orewyn:player/join`: raised when the player enters play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerJoin {
    /// The player.
    pub player: PlayerHandle,
    /// The player's UUID, as text.
    pub uuid: String,
    /// The player's name.
    pub name: String,
}

/// `orewyn:player/move`: one movement packet of a client. A cancel sets the
/// client back to its last accepted position.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerMove {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events, such as pongs.
    pub seq: u64,
    /// `[x, y, z]`, when the packet moves.
    pub position: Option<[f64; 3]>,
    /// `[yaw, pitch]`, when the packet turns.
    pub rotation: Option<[f32; 2]>,
    /// The client says it stands on the ground.
    pub on_ground: bool,
    /// The client says it pushes against a wall.
    pub horizontal_collision: bool,
}

/// `orewyn:player/pong`: a client answered a ping. React to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPong {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events, such as moves.
    pub seq: u64,
    /// The id of the ping.
    pub id: i32,
}

/// `orewyn:player/menu-click`: a click on a slot of a menu. React to it; the
/// click moved no item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMenuClick {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that opened the menu: compare it with your own.
    pub plugin: String,
    /// The plugin's number for the menu.
    pub menu: u32,
    /// The slot, 0 at the top left.
    pub slot: u8,
    /// The mouse button: 0 left, 1 right.
    pub button: u8,
    /// Whether the player held shift.
    pub shift: bool,
}

/// `orewyn:player/menu-text`: a player typed in the text field of a menu on an
/// anvil screen. React to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMenuText {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that opened the menu: compare it with your own.
    pub plugin: String,
    /// The plugin's number for the menu.
    pub menu: u32,
    /// The whole text of the field.
    pub text: String,
}

/// `orewyn:player/menu-closed`: the player closed a menu, another menu took its
/// place or the player changed worlds. React to it. Your own
/// [`close_menu`](crate::Ctx::close_menu) raises nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMenuClosed {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that opened the menu.
    pub plugin: String,
    /// The plugin's number for the menu.
    pub menu: u32,
}

/// The fields of `orewyn:player/move`.
pub const MOVE_FIELDS: &[FieldDef] = &[FieldDef {
    field: "cancel",
    rule: Rule::Veto,
    kinds: &[Kind::Allow, Kind::Cancel],
}];

/// The fields of `orewyn:player/login`.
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
    FieldDef {
        field: "instance",
        rule: Rule::Value,
        kinds: &[Kind::Override, Kind::Set],
    },
];

/// The fields of `orewyn:player/join`.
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
    const NAME: &'static str = "orewyn:player/login";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerLogin(p) => Some(p),
            _ => None,
        }
    }
}

impl Event for PlayerJoin {
    const NAME: &'static str = "orewyn:player/join";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerJoin(p) => Some(p),
            _ => None,
        }
    }
}

impl Event for PlayerMove {
    const NAME: &'static str = "orewyn:player/move";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerMove(p) => Some(p),
            _ => None,
        }
    }
}

impl Event for PlayerPong {
    const NAME: &'static str = "orewyn:player/pong";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerPong(p) => Some(p),
            _ => None,
        }
    }
}

impl Event for PlayerMenuClick {
    const NAME: &'static str = "orewyn:player/menu-click";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerMenuClick(p) => Some(p),
            _ => None,
        }
    }
}

impl Event for PlayerMenuClosed {
    const NAME: &'static str = "orewyn:player/menu-closed";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerMenuClosed(p) => Some(p),
            _ => None,
        }
    }
}

impl Event for PlayerMenuText {
    const NAME: &'static str = "orewyn:player/menu-text";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerMenuText(p) => Some(p),
            _ => None,
        }
    }
}

impl Cancellable for PlayerMove {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}

impl Cancellable for PlayerLogin {
    const FIELDS: &'static [FieldDef] = LOGIN_FIELDS;
}

impl Decisions<PlayerJoin> {
    decide_fn!(
        /// Adds a step to the text above the player list.
        transform_tab_header, JOIN_FIELDS, "tab-header", Transform(Step));
    decide_fn!(
        /// Adds a step to the text below the player list.
        transform_tab_footer, JOIN_FIELDS, "tab-footer", Transform(Step));
}
