//! The player events: login, join and what a client does in play.

use super::decl::{CANCEL, TEXT, event, value};
use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::{FieldDef, Kind, Rule, decide_fn};
use super::{Decisions, Raised, Step};
use crate::Uuid;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;
use crate::{Rotation, Vec3};

/// `orewyn:player/login`: raised after the session check and before login success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerLogin {
    /// The player's UUID.
    pub uuid: Uuid,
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

/// `orewyn:player/switch`: raised on a proxy when another instance has
/// accepted a player, before they leave the one that they are on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerSwitch {
    /// The player's UUID.
    pub uuid: Uuid,
    /// The player's name.
    pub name: String,
    /// The name of the instance that they leave.
    pub from: String,
    /// The name of the instance that they go to.
    pub to: String,
    /// Whether the client holds the registry data that `to` uses.
    pub same_registries: bool,
}

/// The fields of `orewyn:player/switch`.
pub const SWITCH_FIELDS: &[FieldDef] = &[veto("loading-screen"), veto("checks")];

/// A field that a cancel wins.
const fn veto(field: &'static str) -> FieldDef {
    FieldDef {
        field,
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    }
}

/// `orewyn:player/join`: raised when the player enters play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerJoin {
    /// The player.
    pub player: PlayerHandle,
    /// The player's UUID.
    pub uuid: Uuid,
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
    /// Where the player is, when the packet moves.
    pub position: Option<Vec3>,
    /// Where the player looks, when the packet turns.
    pub rotation: Option<Rotation>,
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

/// The fields of `orewyn:player/move`.
pub const MOVE_FIELDS: &[FieldDef] = &[CANCEL];

/// The fields of `orewyn:player/login`.
pub const LOGIN_FIELDS: &[FieldDef] = &[CANCEL, value("reason", TEXT), value("instance", TEXT)];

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

event! {
    PlayerLogin => "orewyn:player/login", LOGIN_FIELDS;
    PlayerJoin => "orewyn:player/join";
    PlayerMove => "orewyn:player/move", MOVE_FIELDS;
    PlayerPong => "orewyn:player/pong";
    PlayerSwitch => "orewyn:player/switch";
}

impl Decisions<PlayerSwitch> {
    /// Moves the player with no loading screen: the client stays in play and
    /// keeps its world. It works between two game instances. The screen
    /// stays when the registry data differ, or when the player lands in a
    /// world of another dimension type.
    #[must_use]
    pub fn skip_loading_screen(self) -> Self {
        self.add_op(SWITCH_FIELDS, "loading-screen", super::Op::Cancel)
    }

    /// Skips the loading screen even where the data do not fit: registry
    /// entries that the client lacks, or a world of another dimension type.
    /// The client keeps its own sky and height. A world of another height,
    /// or an entry that it does not know, can end its connection.
    #[must_use]
    pub fn skip_loading_screen_unchecked(self) -> Self {
        self.skip_loading_screen()
            .add_op(SWITCH_FIELDS, "checks", super::Op::Cancel)
    }

    /// Keeps the loading screen, whatever a plugin of lower priority asks.
    #[must_use]
    pub fn keep_loading_screen(self) -> Self {
        self.add_op(SWITCH_FIELDS, "loading-screen", super::Op::Allow)
    }
}

impl Decisions<PlayerJoin> {
    decide_fn!(
        /// Adds a step to the text above the player list.
        transform_tab_header, JOIN_FIELDS, "tab-header", Transform(Step));
    decide_fn!(
        /// Adds a step to the text below the player list.
        transform_tab_footer, JOIN_FIELDS, "tab-footer", Transform(Step));
}

pub(super) fn moved(player: PlayerHandle, seq: u64, m: &pe::Movement) -> Raised {
    Raised::PlayerMove(PlayerMove {
        player,
        seq,
        position: m.position.map(|p| [p.x, p.y, p.z]).map(Into::into),
        rotation: m.rotation.map(|r| [r.yaw, r.pitch]).map(Into::into),
        on_ground: m.on_ground,
        horizontal_collision: m.horizontal_collision,
    })
}
