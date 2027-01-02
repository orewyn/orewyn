//! The methods of this build. One row of [`METHODS`] is one method: its
//! parameter, result and handler. `rpc.discover` is made from the table.

use std::time::Duration;

use crate::model::{EdgeLink, ManagementCall, ManagementReply, PregenerationCall, SettingName};
use crate::net::jsonrpc::RpcError;

use super::backups;
use super::lists::{self, Verb};
use super::log;
use super::method::Method;
use super::plugins;
use super::pregeneration;
use super::profiler;
use super::schema::{
    BACKUPS, INCOMING_IP_BAN, IP_BAN, KICK_PLAYER, LOG_FILTER, OPERATOR, PLAYER, PLUGIN,
    PREGENERATION_RUN, PREGENERATION_START, PROFILE, SERVER_STATE, SYSTEM_MESSAGE, Schema,
    TYPED_RULE, UNTYPED_RULE, USER_BAN, WORLD, WORLD_RULE,
};
use super::{rules, server, settings, worlds};

/// Time for the kernel to answer a call.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const PLUGINS: Schema = Schema::Array(&PLUGIN);
const WORLDS: Schema = Schema::Array(&WORLD);
const RUNS: Schema = Schema::Array(&PREGENERATION_RUN);
const PLAYERS: Schema = Schema::Array(&PLAYER);
const OPERATORS: Schema = Schema::Array(&OPERATOR);
const BANS: Schema = Schema::Array(&USER_BAN);
const IP_BANS: Schema = Schema::Array(&IP_BAN);
const INCOMING_IP_BANS: Schema = Schema::Array(&INCOMING_IP_BAN);
const KICKS: Schema = Schema::Array(&KICK_PLAYER);
const ADDRESSES: Schema = Schema::Array(&Schema::String);
const RULES: Schema = Schema::Array(&TYPED_RULE);

methods! {
    @orewyn "plugins" "List the plugins and whether they run"
        None => "plugins" PLUGINS,
        |links, _| Box::pin(async move { Ok(plugins::list(&links.access)) });
    @orewyn "log/subscribe" "Follow the log from a lowest level, of all or of one plugin"
        Some(("filter", LOG_FILTER)) => "subscribed" Schema::Bool,
        |links, param| Box::pin(async move { log::subscribe(links, param) });
    @orewyn "log/unsubscribe" "Stop following the log"
        None => "unsubscribed" Schema::Bool,
        |links, _| Box::pin(async move { Ok(log::unsubscribe(links)) });
    @orewyn "worlds" "List the loaded worlds"
        None => "worlds" WORLDS,
        |links, _| Box::pin(worlds::list(links));
    @orewyn "worlds/gamerules" "Get the game rules of a world and their current values"
        Some(("world", Schema::String)) => "gamerules" RULES,
        |links, param| Box::pin(worlds::game_rules(links, param));
    @orewyn "worlds/gamerules/update" "Update a game rule of a world and of those that share its save"
        Some(("gamerule", WORLD_RULE)) => "gamerule" TYPED_RULE,
        |links, param| Box::pin(worlds::update(links, param));
    @orewyn "backups" "List the backups, whether one is running and how the last one ended"
        None => "backups" BACKUPS,
        |links, _| Box::pin(backups::list(links));
    @orewyn "backups/start" "Start a backup"
        None => "started" Schema::Bool,
        |links, _| Box::pin(backups::start(links));
    @orewyn "pregeneration" "List the pre-generation runs"
        None => "runs" RUNS,
        |links, _| Box::pin(pregeneration::list(links));
    @orewyn "pregeneration/start" "Start a pre-generation run of a world"
        Some(("run", PREGENERATION_START)) => "runs" RUNS,
        |links, param| Box::pin(pregeneration::start(links, param));
    @orewyn "pregeneration/pause" "Pause the pre-generation run of a world"
        Some(("world", Schema::String)) => "runs" RUNS,
        |links, param| Box::pin(pregeneration::steer(links, param, PregenerationCall::Pause));
    @orewyn "pregeneration/resume" "Resume the pre-generation run of a world"
        Some(("world", Schema::String)) => "runs" RUNS,
        |links, param| Box::pin(pregeneration::steer(links, param, PregenerationCall::Resume));
    @orewyn "pregeneration/cancel" "Cancel the pre-generation run of a world"
        Some(("world", Schema::String)) => "runs" RUNS,
        |links, param| Box::pin(pregeneration::steer(links, param, PregenerationCall::Cancel));
    @orewyn "profiler" "Get whether the plugin profiler runs"
        None => "running" Schema::Bool,
        |links, _| Box::pin(profiler::running(links, None));
    @orewyn "profiler/start" "Start a run of the plugin profiler"
        None => "running" Schema::Bool,
        |links, _| Box::pin(profiler::running(links, Some(true)));
    @orewyn "profiler/stop" "Stop the run of the plugin profiler and get its report"
        None => "profile" PROFILE,
        |links, _| Box::pin(profiler::stop(links));
    "server/status" "Get server status"
        None => "status" SERVER_STATE,
        |links, _| Box::pin(server::status(links));
    "server/save" "Save server state"
        Some(("flush", Schema::Bool)) => "saving" Schema::Bool,
        |links, _| Box::pin(server::save(links));
    "server/stop" "Stop server"
        None => "stopping" Schema::Bool,
        |links, _| Box::pin(server::stop(links));
    "server/system_message" "Send a system message"
        Some(("message", SYSTEM_MESSAGE)) => "sent" Schema::Bool,
        |links, param| Box::pin(server::system_message(links, param));
    "serversettings/status_heartbeat_interval" "Get the interval in seconds between server status heartbeats"
        None => "seconds" Schema::Int,
        |links, _| Box::pin(async move { Ok(server::heartbeat(links)) });
    "serversettings/status_heartbeat_interval/set" "Set the interval in seconds between server status heartbeats"
        Some(("seconds", Schema::Int)) => "seconds" Schema::Int,
        |links, param| Box::pin(async move { server::set_heartbeat(links, param.as_ref()) });
    "serversettings/motd" "Get the server's message of the day displayed to players"
        None => "message" Schema::String, get!(Motd);
    "serversettings/motd/set" "Set the server's message of the day displayed to players"
        Some(("message", Schema::String)) => "message" Schema::String, set!(Motd);
    "serversettings/max_players" "Get the maximum number of players allowed to connect to the server"
        None => "max" Schema::Int, get!(MaxPlayers);
    "serversettings/max_players/set" "Set the maximum number of players allowed to connect to the server"
        Some(("max", Schema::Int)) => "max" Schema::Int, set!(MaxPlayers);
    "serversettings/use_allowlist" "Get whether the allowlist is enabled on the server"
        None => "used" Schema::Bool, get!(UseAllowlist);
    "serversettings/use_allowlist/set" "Enable or disable the allowlist on the server (controls whether only allowlisted players can join)"
        Some(("use", Schema::Bool)) => "used" Schema::Bool, set!(UseAllowlist);
    "serversettings/accept_transfers" "Get whether the server accepts player transfers from other servers"
        None => "accepted" Schema::Bool, get!(AcceptTransfers);
    "serversettings/accept_transfers/set" "Enable or disable accepting player transfers from other servers"
        Some(("accept", Schema::Bool)) => "accepted" Schema::Bool, set!(AcceptTransfers);
    "serversettings/view_distance" "Get the server's view distance in chunks"
        None => "distance" Schema::Int, get!(ViewDistance);
    "serversettings/view_distance/set" "Set the server's view distance in chunks"
        Some(("distance", Schema::Int)) => "distance" Schema::Int, set!(ViewDistance);
    "serversettings/enforce_allowlist" "Get whether allowlist enforcement is enabled (kicks players immediately when removed from allowlist)"
        None => "enforced" Schema::Bool, get!(EnforceAllowlist);
    "serversettings/enforce_allowlist/set" "Enable or disable allowlist enforcement (when enabled, players are kicked immediately upon removal from allowlist)"
        Some(("enforce", Schema::Bool)) => "enforced" Schema::Bool, set!(EnforceAllowlist);
    "serversettings/status_replies" "Get whether the server responds to connection status requests"
        None => "enabled" Schema::Bool, get!(StatusReplies);
    "serversettings/status_replies/set" "Enable or disable the server responding to connection status requests"
        Some(("enable", Schema::Bool)) => "enabled" Schema::Bool, set!(StatusReplies);
    "serversettings/hide_online_players" "Get whether the server hides online player information from status queries"
        None => "hidden" Schema::Bool, get!(HideOnlinePlayers);
    "serversettings/hide_online_players/set" "Enable or disable hiding online player information from status queries"
        Some(("hide", Schema::Bool)) => "hidden" Schema::Bool, set!(HideOnlinePlayers);
    "serversettings/player_idle_timeout" "Get the number of seconds before idle players are automatically kicked from the server"
        None => "seconds" Schema::Int, get!(PlayerIdleTimeout);
    "serversettings/player_idle_timeout/set" "Set the number of seconds before idle players are automatically kicked from the server"
        Some(("seconds", Schema::Int)) => "seconds" Schema::Int, set!(PlayerIdleTimeout);
    "serversettings/operator_user_permission_level" "Get default operator permission level"
        None => "level" Schema::Int, get!(OperatorUserPermissionLevel);
    "serversettings/operator_user_permission_level/set" "Set default operator permission level"
        Some(("level", Schema::Int)) => "level" Schema::Int, set!(OperatorUserPermissionLevel);
    "serversettings/pause_when_empty_seconds" "Get the number of seconds before the game is automatically paused when no players are online"
        None => "seconds" Schema::Int, get!(PauseWhenEmptySeconds);
    "serversettings/pause_when_empty_seconds/set" "Set the number of seconds before the game is automatically paused when no players are online"
        Some(("seconds", Schema::Int)) => "seconds" Schema::Int, set!(PauseWhenEmptySeconds);
    "serversettings/spawn_protection_radius" "Get the spawn protection radius in blocks (only operators can edit within this area)"
        None => "radius" Schema::Int, get!(SpawnProtectionRadius);
    "serversettings/spawn_protection_radius/set" "Set the spawn protection radius in blocks (only operators can edit within this area)"
        Some(("radius", Schema::Int)) => "radius" Schema::Int, set!(SpawnProtectionRadius);
    "serversettings/allow_flight" "Get whether flight is allowed for players in Survival mode"
        None => "allowed" Schema::Bool, get!(AllowFlight);
    "serversettings/allow_flight/set" "Allow or disallow flight for players in Survival mode"
        Some(("allow", Schema::Bool)) => "allowed" Schema::Bool, set!(AllowFlight);
    "serversettings/game_mode" "Get the server's default game mode"
        None => "mode" Schema::GameMode, get!(GameMode);
    "serversettings/game_mode/set" "Set the server's default game mode"
        Some(("mode", Schema::GameMode)) => "mode" Schema::GameMode, set!(GameMode);
    "serversettings/force_game_mode" "Get whether players are forced to use the server's default game mode"
        None => "forced" Schema::Bool, get!(ForceGameMode);
    "serversettings/force_game_mode/set" "Enable or disable forcing players to use the server's default game mode"
        Some(("force", Schema::Bool)) => "forced" Schema::Bool, set!(ForceGameMode);
    "serversettings/entity_broadcast_range" "Get the entity broadcast range as a percentage"
        None => "percentage_points" Schema::Int, get!(EntityBroadcastRange);
    "serversettings/entity_broadcast_range/set" "Set the entity broadcast range as a percentage"
        Some(("percentage_points", Schema::Int)) => "percentage_points" Schema::Int, set!(EntityBroadcastRange);
    "serversettings/simulation_distance" "Get the server's simulation distance in chunks"
        None => "distance" Schema::Int, get!(SimulationDistance);
    "serversettings/simulation_distance/set" "Set the server's simulation distance in chunks"
        Some(("distance", Schema::Int)) => "distance" Schema::Int, set!(SimulationDistance);
    "serversettings/autosave" "Get whether automatic world saving is enabled on the server"
        None => "enabled" Schema::Bool, get!(Autosave);
    "serversettings/autosave/set" "Enable or disable automatic world saving on the server"
        Some(("enable", Schema::Bool)) => "enabled" Schema::Bool, set!(Autosave);
    "serversettings/difficulty" "Get the current difficulty level of the server"
        None => "difficulty" Schema::Difficulty,
        |links, _| Box::pin(settings::difficulty(links));
    "serversettings/difficulty/set" "Set the difficulty level of the server"
        Some(("difficulty", Schema::Difficulty)) => "difficulty" Schema::Difficulty,
        |links, param| Box::pin(settings::set_difficulty(links, param));
    "gamerules" "Get the available game rule keys and their current values"
        None => "gamerules" RULES,
        |links, _| Box::pin(rules::list(links));
    "gamerules/update" "Update game rule value"
        Some(("gamerule", UNTYPED_RULE)) => "gamerule" TYPED_RULE,
        |links, param| Box::pin(rules::update(links, param));
    "players" "Get all connected players"
        None => "players" PLAYERS,
        |links, _| Box::pin(lists::players(&links.kernel));
    "players/kick" "Kick players"
        Some(("kick", KICKS)) => "kicked" PLAYERS,
        |links, param| Box::pin(lists::kick(&links.kernel, param));
    "allowlist" "Get the allowlist"
        None => "allowlist" PLAYERS, list!(allowlist, Get);
    "allowlist/set" "Set the allowlist"
        Some(("players", PLAYERS)) => "allowlist" PLAYERS, list!(allowlist, Set);
    "allowlist/add" "Add players to allowlist"
        Some(("add", PLAYERS)) => "allowlist" PLAYERS, list!(allowlist, Add);
    "allowlist/remove" "Remove players from allowlist"
        Some(("remove", PLAYERS)) => "allowlist" PLAYERS, list!(allowlist, Remove);
    "allowlist/clear" "Clear all players in allowlist"
        None => "allowlist" PLAYERS, list!(allowlist, Clear);
    "operators" "Get all oped players"
        None => "operators" OPERATORS, list!(operators, Get);
    "operators/set" "Set all oped players"
        Some(("operators", OPERATORS)) => "operators" OPERATORS, list!(operators, Set);
    "operators/add" "Op players"
        Some(("add", OPERATORS)) => "operators" OPERATORS, list!(operators, Add);
    "operators/remove" "Deop players"
        Some(("remove", PLAYERS)) => "operators" OPERATORS, list!(operators, Remove);
    "operators/clear" "Deop all players"
        None => "operators" OPERATORS, list!(operators, Clear);
    "bans" "Get the ban list"
        None => "banlist" BANS, list!(bans, Get);
    "bans/set" "Set the banlist"
        Some(("bans", BANS)) => "banlist" BANS, list!(bans, Set);
    "bans/add" "Add players to ban list"
        Some(("add", BANS)) => "banlist" BANS, list!(bans, Add);
    "bans/remove" "Remove players from ban list"
        Some(("remove", PLAYERS)) => "banlist" BANS, list!(bans, Remove);
    "bans/clear" "Clear all players in ban list"
        None => "banlist" BANS, list!(bans, Clear);
    "ip_bans" "Get the ip ban list"
        None => "banlist" IP_BANS, list!(ip_bans, Get);
    "ip_bans/set" "Set the ip banlist"
        Some(("banlist", IP_BANS)) => "banlist" IP_BANS, list!(ip_bans, Set);
    "ip_bans/add" "Add ip to ban list"
        Some(("add", INCOMING_IP_BANS)) => "banlist" IP_BANS, list!(ip_bans, Add);
    "ip_bans/remove" "Remove ip from ban list"
        Some(("ip", ADDRESSES)) => "banlist" IP_BANS, list!(ip_bans, Remove);
    "ip_bans/clear" "Clear all ips in ban list"
        None => "banlist" IP_BANS, list!(ip_bans, Clear);
}

pub(super) async fn ask(
    kernel: &EdgeLink,
    call: ManagementCall,
) -> Result<ManagementReply, RpcError> {
    // A save answers when it is written, which a backup may hold up for minutes.
    let save = matches!(call, ManagementCall::Save);
    let timeout = if save { Duration::MAX } else { CALL_TIMEOUT };
    match tokio::time::timeout(timeout, kernel.manage(call)).await {
        Ok(Ok(reply)) => Ok(reply),
        Ok(Err(_)) | Err(_) => Err(RpcError::internal("The instance did not answer")),
    }
}
