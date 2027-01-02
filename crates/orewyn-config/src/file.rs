//! The file as written: every key with its default.

use serde::{Deserialize, Serialize};

use crate::config::admin::{MetricsFile, RconFile};
use crate::config::events::EventsFile;
use crate::config::http::HttpFile;
use crate::config::limits::LimitsFile;
use crate::config::plugins::PluginsFile;
use crate::config::templates::TemplatesFile;
use crate::config::worlds::WorldsFile;
use crate::secret::Secret;

/// The config file. Every key is optional; missing keys take the defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the file mirrors flat TOML keys; Config turns them into enums"
)]
pub struct ConfigFile {
    /// The version of the schema that the file is written for.
    pub config_version: u32,
    /// What this instance is in a cluster.
    pub mode: crate::config::cluster::InstanceMode,
    /// The cluster of an instance that is not standalone.
    pub cluster: crate::config::cluster::ClusterFile,
    /// IP address to listen on.
    pub bind: String,
    /// TCP port.
    pub port: u16,
    /// Message of the day in the server list.
    pub motd: String,
    /// Path to a 64x64 PNG for the server list, or empty for none.
    pub favicon: String,
    /// Player count shown as the maximum.
    pub max_players: u32,
    /// Check players with the Mojang session server.
    pub online_mode: bool,
    /// Refuse a player who joined Mojang from another address.
    pub prevent_proxy_connections: bool,
    /// Compress packets of at least this many bytes; -1 turns compression off.
    pub compression_threshold: i32,
    /// Accept clients that arrive by a transfer from another server.
    pub allow_transfers: bool,
    /// Most open connections in total.
    pub max_connections: u32,
    /// Most open connections from one IPv4 address or IPv6 `/64`.
    pub max_connections_per_address: u32,
    /// Load balancers whose PROXY protocol header names the client; empty is off.
    pub proxy_protocol_trusted: Vec<String>,
    /// Milliseconds between keep-alives.
    pub keep_alive_interval_ms: u64,
    /// Milliseconds a client has to answer a keep-alive.
    pub keep_alive_timeout_ms: u64,
    /// Milliseconds a client has for each step before play.
    pub login_timeout_ms: u64,
    /// Milliseconds a client has in total to reach play after it connects.
    pub pre_play_timeout_ms: u64,
    /// Logins a minute that one address may start.
    pub max_logins_per_address_per_minute: u32,
    /// Packets a second that a client in play may send on average.
    pub max_packets_per_second: u32,
    /// Seconds of chat messages that a player may save up; 0 is no limit.
    pub chat_spam_threshold_seconds: u32,
    /// The same for commands, which count apart from chat.
    pub command_spam_threshold_seconds: u32,
    /// URL of the Minecraft services discovery document, which names the
    /// session check endpoint.
    pub services_discovery_url: Secret,
    /// Milliseconds each request to the session service may take.
    pub session_timeout_ms: u64,
    /// Directory created by `orewyn extract-data`.
    pub data_dir: String,
    /// The vanilla `ops.json` with the operators; a missing file means none.
    pub ops_file: String,
    /// What happens to the signatures of chat.
    pub chat_signing: crate::config::ChatSigning,
    /// The vanilla `whitelist.json`.
    pub whitelist_file: String,
    /// The vanilla `banned-players.json`.
    pub banned_players_file: String,
    /// The vanilla `banned-ips.json`.
    pub banned_ips_file: String,
    /// The runs of `pregenerate` that are not finished.
    pub pregenerate_file: String,
    /// The players seen and looked up.
    pub user_cache_file: String,
    /// Only players on the whitelist and operators may join.
    pub white_list: bool,
    /// Kick a player who is taken off the whitelist while it is on.
    pub enforce_whitelist: bool,
    /// Answer server list pings.
    pub enable_status: bool,
    /// Name no players in the server list.
    pub hide_online_players: bool,
    /// Minutes without an action before a player is kicked; 0 never.
    pub player_idle_timeout: u32,
    /// The level that `op` gives, 0 to 4.
    pub op_permission_level: u8,
    /// The level that data pack functions are read and run at, 0 to 4.
    pub function_permission_level: u8,
    /// Seconds with no player after which the worlds stand still; 0 never.
    pub pause_when_empty_seconds: u32,
    /// Blocks around the spawn point that only operators change; 0 none.
    pub spawn_protection: u32,
    /// Let a player float without being able to fly.
    pub allow_flight: bool,
    /// The game mode of a new player in a world that sets none.
    pub gamemode: String,
    /// Give that mode at every join.
    pub force_gamemode: bool,
    /// The tracking ranges of entities, in percent.
    pub entity_broadcast_range_percentage: u32,
    /// Tell operators what the console's commands did.
    pub broadcast_console_to_ops: bool,
    /// Tell operators what RCON's commands did.
    pub broadcast_rcon_to_ops: bool,
    /// Built-in commands and permission levels.
    pub commands: crate::config::commands::CommandsFile,
    /// The level of the log and the files it is kept in.
    pub log: crate::config::log::LogFile,
    /// Longest one tick may run before the process ends; 0 for no limit.
    pub max_tick_time_ms: u64,
    /// Directory for crash reports.
    pub crash_report_dir: String,
    /// Accepting players from a proxy.
    pub forwarding: crate::config::forwarding::ForwardingFile,
    /// The persistent worlds and the default world.
    pub worlds: WorldsFile,
    /// Named, read-only worlds that temporary worlds copy.
    pub templates: TemplatesFile,
    /// Plugin folder, toggles and approvals.
    pub plugins: PluginsFile,
    /// Time and memory limits for plugin calls.
    pub plugin_limits: LimitsFile,
    /// Reloading plugins while the instance runs.
    pub plugin_reload: crate::config::reload::ReloadFile,
    /// The event pipeline and the inspector.
    pub events: EventsFile,
    /// The database that plugins share.
    pub database: crate::config::database::DatabaseFile,
    /// The storage of a service instance.
    pub service: crate::config::service::ServiceFile,
    /// Copies of the saved worlds.
    pub backup: crate::config::backup::BackupFile,
    /// Recording for deterministic replay.
    pub replay: crate::config::replay::ReplayFile,
    /// Which parts of a world are active.
    pub regions: crate::config::regions::RegionsFile,
    /// Workers and queued calls of the tick.
    pub tick: crate::config::regions::TickFile,
    /// The metrics endpoint.
    pub metrics: MetricsFile,
    /// The health listener.
    pub health: crate::config::health::HealthFile,
    /// Pushing telemetry to a collector.
    pub otlp: crate::config::otlp::OtlpFile,
    /// What a player is shown while joining.
    pub join: crate::config::join::JoinFile,
    /// Remote console.
    pub rcon: RconFile,
    /// The management protocol.
    pub management: crate::config::management::ManagementFile,
    /// The HTTP listener of the plugins.
    pub http: HttpFile,
    /// The vanilla Query protocol.
    pub query: crate::config::query::QueryFile,
}

impl Default for ConfigFile {
    fn default() -> Self {
        Self {
            config_version: crate::config::CONFIG_VERSION,
            mode: crate::config::cluster::InstanceMode::default(),
            cluster: crate::config::cluster::ClusterFile::default(),
            bind: "0.0.0.0".to_owned(),
            port: 25565,
            motd: "An Orewyn server".to_owned(),
            favicon: String::new(),
            max_players: 20,
            online_mode: true,
            prevent_proxy_connections: false,
            compression_threshold: 256,
            allow_transfers: false,
            max_connections: 1024,
            max_connections_per_address: 8,
            proxy_protocol_trusted: Vec::new(),
            keep_alive_interval_ms: 15_000,
            keep_alive_timeout_ms: 30_000,
            login_timeout_ms: 30_000,
            pre_play_timeout_ms: 60_000,
            max_logins_per_address_per_minute: 60,
            max_packets_per_second: 500,
            chat_spam_threshold_seconds: 10,
            command_spam_threshold_seconds: 10,
            services_discovery_url: "https://discovery.minecraftservices.com/minecraft/client"
                .into(),
            session_timeout_ms: 10_000,
            data_dir: "data/vanilla".to_owned(),
            ops_file: "ops.json".to_owned(),
            chat_signing: crate::config::ChatSigning::default(),
            whitelist_file: "whitelist.json".to_owned(),
            banned_players_file: "banned-players.json".to_owned(),
            banned_ips_file: "banned-ips.json".to_owned(),
            pregenerate_file: "pregenerate.json".to_owned(),
            user_cache_file: "usercache.json".to_owned(),
            white_list: false,
            enforce_whitelist: false,
            enable_status: true,
            hide_online_players: false,
            player_idle_timeout: 0,
            op_permission_level: 4,
            function_permission_level: 2,
            pause_when_empty_seconds: 60,
            spawn_protection: 16,
            allow_flight: false,
            gamemode: "survival".to_owned(),
            force_gamemode: false,
            entity_broadcast_range_percentage: 100,
            broadcast_console_to_ops: true,
            broadcast_rcon_to_ops: true,
            commands: crate::config::commands::CommandsFile::default(),
            log: crate::config::log::LogFile::default(),
            max_tick_time_ms: 60_000,
            crash_report_dir: "crash-reports".to_owned(),
            forwarding: crate::config::forwarding::ForwardingFile::default(),
            worlds: WorldsFile::default(),
            templates: TemplatesFile::default(),
            plugins: PluginsFile::default(),
            plugin_limits: LimitsFile::default(),
            plugin_reload: crate::config::reload::ReloadFile::default(),
            events: EventsFile::default(),
            database: crate::config::database::DatabaseFile::default(),
            service: crate::config::service::ServiceFile::default(),
            backup: crate::config::backup::BackupFile::default(),
            replay: crate::config::replay::ReplayFile::default(),
            regions: crate::config::regions::RegionsFile::default(),
            tick: crate::config::regions::TickFile::default(),
            metrics: MetricsFile::default(),
            health: crate::config::health::HealthFile::default(),
            otlp: crate::config::otlp::OtlpFile::default(),
            join: crate::config::join::JoinFile::default(),
            rcon: RconFile::default(),
            management: crate::config::management::ManagementFile::default(),
            http: HttpFile::default(),
            query: crate::config::query::QueryFile::default(),
        }
    }
}
