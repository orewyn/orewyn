//! The notifications of this build: one row of [`NOTIFICATIONS`] each, which
//! `rpc.discover` lists, and the message of each [`Notice`].

use orewyn_model::Notice;
use serde_json::{Value, json};

use super::schema::{IP_BAN, OPERATOR, PLAYER, Schema, USER_BAN};

/// One notification.
pub(super) struct Notification {
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) param: (&'static str, Schema),
}

/// `ID "name" "description" schema;`, with the values of vanilla. Each calls
/// its parameter `player`.
macro_rules! notifications {
    ($($id:ident $name:literal $description:literal $schema:expr;)+) => {
        $(
            const $id: Notification = Notification {
                name: concat!("minecraft:notification/", $name),
                description: $description,
                param: ("player", $schema),
            };
        )+
        /// Every notification that this build sends.
        pub(super) const NOTIFICATIONS: &[Notification] = &[$($id),+];
    };
}

notifications! {
    JOINED "players/joined" "Player joined" PLAYER;
    LEFT "players/left" "Player left" PLAYER;
    OPPED "operators/added" "Player was oped" OPERATOR;
    DEOPPED "operators/removed" "Player was deoped" OPERATOR;
    ALLOWED "allowlist/added" "Player was added to allowlist" PLAYER;
    DISALLOWED "allowlist/removed" "Player was removed from allowlist" PLAYER;
    IP_BANNED "ip_bans/added" "Ip was added to ip ban list" IP_BAN;
    IP_PARDONED "ip_bans/removed" "Ip was removed from ip ban list" Schema::String;
    BANNED "bans/added" "Player was added to ban list" USER_BAN;
    PARDONED "bans/removed" "Player was removed from ban list" PLAYER;
}

/// The message of one notice.
pub(super) fn message(notice: &Notice) -> Value {
    let (kind, value) = match notice {
        Notice::Joined(p) => (JOINED, json!(p)),
        Notice::Left(p) => (LEFT, json!(p)),
        Notice::Allowed(p) => (ALLOWED, json!(p)),
        Notice::Disallowed(p) => (DISALLOWED, json!(p)),
        Notice::Opped(o) => (OPPED, json!(o)),
        Notice::Deopped(o) => (DEOPPED, json!(o)),
        Notice::Banned(b) => (BANNED, json!(b)),
        Notice::Pardoned(p) => (PARDONED, json!(p)),
        Notice::IpBanned(b) => (IP_BANNED, json!(b)),
        Notice::IpPardoned(ip) => (IP_PARDONED, json!(ip)),
    };
    json!({ "jsonrpc": "2.0", "method": kind.name, "params": [value] })
}
