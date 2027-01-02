//! The notifications of this build: one row of [`NOTIFICATIONS`] each, which
//! `rpc.discover` lists, and the message of each [`Notice`].

use crate::instance::logging::follow::Told;
use crate::model::Notice;
use serde_json::{Value, json};

use super::backups;
use super::plugins;
use super::rules;
use super::schema::{
    BACKUP_END, IP_BAN, LOG_LINE, OPERATOR, PLAYER, PLUGIN_CHANGE, PREGENERATION_END,
    PREGENERATION_RUN, SERVER_STATE, Schema, TYPED_RULE, USER_BAN, WORLD_RULE_CHANGE,
};
use super::worlds;

/// One notification.
pub(super) struct Notification {
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) param: Option<(&'static str, Schema)>,
}

/// `ID "name" "description" parameter;`, with the values of vanilla. One of
/// Orewyn's own starts with `@orewyn`.
macro_rules! notifications {
    ($($(@ $own:ident)? $id:ident $name:literal $description:literal $param:expr;)+) => {
        $(
            const $id: Notification = Notification {
                name: concat!(namespace!($($own)?), "notification/", $name),
                description: $description,
                param: $param,
            };
        )+
        /// Every notification that this build sends.
        pub(super) const NOTIFICATIONS: &[Notification] = &[$($id),+];
    };
}

/// Each parameter about a player is called `player`.
macro_rules! player {
    ($schema:expr) => {
        Some(("player", $schema))
    };
}

notifications! {
    STARTED "server/started" "Server started" None;
    STOPPING "server/stopping" "Server shutting down" None;
    SAVING "server/saving" "Server save started" None;
    SAVED "server/saved" "Server save completed" None;
    ACTIVITY "server/activity"
        "Server activity occurred. Rate limited to 1 notification per 30 seconds" None;
    STATUS "server/status" "Server status heartbeat, including before the server has spun up"
        Some(("status", SERVER_STATE));
    JOINED "players/joined" "Player joined" player!(PLAYER);
    LEFT "players/left" "Player left" player!(PLAYER);
    OPPED "operators/added" "Player was oped" player!(OPERATOR);
    DEOPPED "operators/removed" "Player was deoped" player!(OPERATOR);
    ALLOWED "allowlist/added" "Player was added to allowlist" player!(PLAYER);
    DISALLOWED "allowlist/removed" "Player was removed from allowlist" player!(PLAYER);
    IP_BANNED "ip_bans/added" "Ip was added to ip ban list" player!(IP_BAN);
    IP_PARDONED "ip_bans/removed" "Ip was removed from ip ban list" player!(Schema::String);
    BANNED "bans/added" "Player was added to ban list" player!(USER_BAN);
    PARDONED "bans/removed" "Player was removed from ban list" player!(PLAYER);
    RULE_UPDATED "gamerules/updated" "Gamerule was changed"
        Some(("gamerule", TYPED_RULE));
    @orewyn WORLD_RULE_UPDATED "worlds/gamerules/updated" "Gamerule of a world was changed"
        Some(("change", WORLD_RULE_CHANGE));
    @orewyn BACKUP_STARTED "backups/started" "A backup started" None;
    @orewyn BACKUP_ENDED "backups/ended" "A backup ended, well or not"
        Some(("backup", BACKUP_END));
    @orewyn PLUGINS_CHANGED "plugins/changed" "Plugins changed, or a reload of them was refused"
        Some(("change", PLUGIN_CHANGE));
    @orewyn LOG "log/line" "A line of the log that the client follows"
        Some(("line", LOG_LINE));
    @orewyn LOG_DROPPED "log/dropped" "Lines were left out, because the client read too slowly"
        Some(("lines", Schema::Int));
    @orewyn PREGENERATING "pregeneration/progress"
        "A pre-generation run is further. At most once every 5 seconds for a run"
        Some(("run", PREGENERATION_RUN));
    @orewyn PREGENERATED "pregeneration/ended" "A pre-generation run is finished or cancelled"
        Some(("end", PREGENERATION_END));
}

fn notification(kind: &Notification, params: &[Value]) -> Value {
    let mut message = json!({ "jsonrpc": "2.0", "method": kind.name });
    if !params.is_empty() {
        message["params"] = json!(params);
    }
    message
}

/// The message of a followed log, for the client that follows it.
pub(super) fn log(told: Told) -> Value {
    match told {
        Told::Line(line) => notification(&LOG, &[line]),
        Told::Missed(lines) => notification(&LOG_DROPPED, &[json!(lines)]),
    }
}

/// The message of the heartbeat, with what `server/status` answers.
pub(super) fn heartbeat(status: Value) -> Value {
    notification(&STATUS, &[status])
}

/// The message of one notice; `None` for one that is not sent as it is.
pub(super) fn message(notice: &Notice) -> Option<Value> {
    let (kind, value) = match notice {
        Notice::LoginAttempt | Notice::Heartbeat => return None,
        Notice::Started => (STARTED, None),
        Notice::Stopping => (STOPPING, None),
        Notice::Saving => (SAVING, None),
        Notice::Saved => (SAVED, None),
        Notice::Activity => (ACTIVITY, None),
        Notice::Joined(p) => (JOINED, Some(json!(p))),
        Notice::Left(p) => (LEFT, Some(json!(p))),
        Notice::Allowed(p) => (ALLOWED, Some(json!(p))),
        Notice::Disallowed(p) => (DISALLOWED, Some(json!(p))),
        Notice::Opped(o) => (OPPED, Some(json!(o))),
        Notice::Deopped(o) => (DEOPPED, Some(json!(o))),
        Notice::Banned(b) => (BANNED, Some(json!(b))),
        Notice::Pardoned(p) => (PARDONED, Some(json!(p))),
        Notice::IpBanned(b) => (IP_BANNED, Some(json!(b))),
        Notice::IpPardoned(ip) => (IP_PARDONED, Some(json!(ip))),
        Notice::RuleChanged(rule) => (RULE_UPDATED, Some(rules::typed(rule))),
        Notice::WorldRuleChanged { worlds, rule } => {
            (WORLD_RULE_UPDATED, Some(worlds::rule_change(worlds, rule)))
        }
        Notice::BackupStarted => (BACKUP_STARTED, None),
        Notice::BackupEnded(end) => (BACKUP_ENDED, Some(backups::end(end))),
        Notice::Plugins { plugins, refused } => (
            PLUGINS_CHANGED,
            Some(plugins::change(plugins, refused.as_deref())),
        ),
        Notice::Pregenerating(run) => (PREGENERATING, Some(json!(run))),
        Notice::Pregenerated { run, cancelled } => (
            PREGENERATED,
            Some(json!({ "run": run, "cancelled": cancelled })),
        ),
    };
    Some(notification(&kind, value.as_slice()))
}
