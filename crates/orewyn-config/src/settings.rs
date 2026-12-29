//! Typed settings, checked once when the file is read.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use crate::config::admin::{self, RconSettings};
use crate::config::commands::BroadcastToOps;
pub use crate::config::error::ConfigError;
use crate::config::file::ConfigFile;
use crate::config::limits::{self, PluginLimits};
use crate::config::network::{
    ProxyConnections, compression, positive, proxy_connections, refuse_unsupported,
};
use crate::config::plugins::{self, PluginSettings};
use crate::config::templates::{self, TemplateSettings};
use crate::config::worlds::{self, WorldSettings};
use crate::secret::Secret;

/// Whether players are checked with Mojang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Encryption and a session server check.
    Online,
    /// No check. For development only.
    Offline,
}

/// Packet compression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    /// No compression.
    Off,
    /// Compress packets of at least this many bytes.
    Threshold(u32),
}

/// The settings, valid by construction.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    missing_docs,
    reason = "each field is documented on ConfigFile and in KEYS"
)]
pub struct Config {
    pub bind: SocketAddr,
    pub motd: String,
    pub favicon: Option<PathBuf>,
    pub max_players: u32,
    pub mode: Mode,
    pub proxy_connections: ProxyConnections,
    /// The `mode` key and the `[cluster]` table.
    pub cluster: crate::config::cluster::Cluster,
    /// `cluster.name` as written, in every mode; empty when unset.
    pub instance_name: String,
    /// The `[service]` table.
    pub service: crate::config::service::ServiceSettings,
    pub compression: Compression,
    pub allow_transfers: bool,
    pub join: crate::config::join::JoinSettings,
    pub max_connections: usize,
    pub max_connections_per_address: usize,
    pub proxy_protocol_trusted: Vec<(IpAddr, u8)>,
    pub keep_alive_interval: Duration,
    pub keep_alive_timeout: Duration,
    pub login_timeout: Duration,
    pub pre_play_timeout: Duration,
    pub max_packets_per_second: u32,
    pub chat_spam_threshold_seconds: u32,
    pub command_spam_threshold_seconds: u32,
    pub max_logins_per_address_per_minute: u32,
    pub services_discovery_url: Secret,
    pub session_timeout: Duration,
    pub data_dir: PathBuf,
    pub ops_file: PathBuf,
    pub chat_signing: crate::config::ChatSigning,
    pub whitelist_file: PathBuf,
    pub banned_players_file: PathBuf,
    pub banned_ips_file: PathBuf,
    /// The runs of `pregenerate` that are not finished.
    pub pregenerate_file: PathBuf,
    /// The players seen and looked up, for commands that name them.
    pub user_cache_file: PathBuf,
    pub white_list: bool,
    pub sessions: crate::config::sessions::SessionRules,
    pub play: crate::config::play::PlayRules,
    /// Whose commands outside the game the operators hear of.
    pub broadcast_to_ops: BroadcastToOps,
    pub commands: crate::config::commands::CommandsFile,
    /// The operator level of the functions of data packs, 0 to 4.
    pub function_permission_level: u8,
    pub log: crate::config::log::LogSettings,
    pub crash_report_dir: PathBuf,
    /// Longest one tick may run before the process ends; `None` for no limit.
    pub max_tick_time: Option<Duration>,
    /// Where the metrics endpoint listens, when it is on.
    pub metrics: Option<SocketAddr>,
    pub otlp: crate::config::otlp::OtlpSettings,
    pub rcon: Option<RconSettings>,
    /// The management protocol, when it is on.
    pub management: Option<crate::config::management::ManagementSettings>,
    /// Where the HTTP listener of the plugins listens, when it is on.
    pub http: Option<crate::config::http::HttpSettings>,
    /// Where the Query protocol is answered, when it is on.
    pub query: Option<SocketAddr>,
    pub forwarding: crate::config::forwarding::Forwarding,
    pub worlds: WorldSettings,
    pub templates: TemplateSettings,
    pub plugins: PluginSettings,
    pub plugin_limits: PluginLimits,
    pub reload: crate::config::reload::ReloadSettings,
    pub events: crate::config::events::EventSettings,
    pub database: crate::config::database::DatabaseSettings,
    pub backup: crate::config::backup::BackupSettings,
    /// The length of a tick: 50 ms, 20 a second. No key sets it, so only code can: the
    /// integration tests run a faster clock (ADR-0840).
    pub tick_length: Duration,
    pub replay: crate::config::replay::ReplaySettings,
    pub regions: crate::config::regions::RegionSettings,
    /// Whether the file itself holds a password or a secret.
    pub holds_secrets: bool,
    /// The file that the config was read from; `None` for text or defaults.
    pub source: Option<PathBuf>,
    /// The `server.properties` that a start joined with the file.
    pub server_properties: Option<crate::config::ServerProperties>,
    /// The version of the older file that was read; `None` for a current one,
    /// and for text or defaults.
    pub upgraded_from: Option<u32>,
}

impl Default for Config {
    fn default() -> Self {
        // The defaults are valid; a test checks it.
        Self::from_file(ConfigFile::default()).unwrap_or_else(|_| unreachable_default())
    }
}

#[allow(
    clippy::panic,
    reason = "only reachable if the built-in defaults are invalid, which a test rules out"
)]
fn unreachable_default() -> Config {
    panic!("the built-in config defaults are invalid")
}

pub(crate) fn value(key: &'static str, reason: impl Into<String>) -> ConfigError {
    ConfigError::Value {
        key,
        reason: reason.into(),
    }
}

fn mode(online: bool) -> Mode {
    if online { Mode::Online } else { Mode::Offline }
}

fn broadcast_to_ops(f: &ConfigFile) -> BroadcastToOps {
    BroadcastToOps {
        console: f.broadcast_console_to_ops,
        rcon: f.broadcast_rcon_to_ops,
    }
}

impl Config {
    /// Checks a parsed file.
    ///
    /// # Errors
    ///
    /// Fails on a bad value.
    pub fn from_file(f: ConfigFile) -> Result<Self, ConfigError> {
        let broadcast_to_ops = broadcast_to_ops(&f);
        let bind = admin::address("bind", &f.bind, f.port)?;
        refuse_unsupported(&f)?;
        crate::config::network::check(&f)?;
        let sessions = crate::config::sessions::settings(&f)?;
        let play = crate::config::play::settings(&f)?;
        let worlds = worlds::settings(f.worlds.clone())?;
        let backup = crate::config::backup::settings(&f.backup, &worlds)?;
        Ok(Self {
            holds_secrets: crate::config::secrets::in_file(&f),
            cluster: crate::config::cluster::settings(&f)?,
            instance_name: f.cluster.name.clone(),
            bind,
            motd: f.motd,
            favicon: (!f.favicon.is_empty()).then(|| PathBuf::from(f.favicon)),
            max_players: f.max_players,
            mode: mode(f.online_mode),
            proxy_connections: proxy_connections(f.prevent_proxy_connections),
            compression: compression(f.compression_threshold)?,
            allow_transfers: f.allow_transfers,
            join: crate::config::join::settings(&f.join)?,
            max_connections: positive("max-connections", f.max_connections)?,
            max_connections_per_address: positive(
                "max-connections-per-address",
                f.max_connections_per_address,
            )?,
            proxy_protocol_trusted: crate::config::proxy_protocol::settings(
                &f.proxy_protocol_trusted,
            )?,
            keep_alive_interval: Duration::from_millis(f.keep_alive_interval_ms),
            keep_alive_timeout: Duration::from_millis(f.keep_alive_timeout_ms),
            login_timeout: Duration::from_millis(f.login_timeout_ms),
            pre_play_timeout: Duration::from_millis(f.pre_play_timeout_ms),
            max_packets_per_second: f.max_packets_per_second,
            chat_spam_threshold_seconds: f.chat_spam_threshold_seconds,
            command_spam_threshold_seconds: f.command_spam_threshold_seconds,
            max_logins_per_address_per_minute: f.max_logins_per_address_per_minute,
            services_discovery_url: f.services_discovery_url,
            session_timeout: Duration::from_millis(f.session_timeout_ms),
            data_dir: PathBuf::from(f.data_dir),
            ops_file: PathBuf::from(f.ops_file),
            chat_signing: f.chat_signing,
            whitelist_file: PathBuf::from(f.whitelist_file),
            banned_players_file: PathBuf::from(f.banned_players_file),
            banned_ips_file: PathBuf::from(f.banned_ips_file),
            pregenerate_file: PathBuf::from(f.pregenerate_file),
            user_cache_file: PathBuf::from(f.user_cache_file),
            white_list: f.white_list,
            sessions,
            play,
            broadcast_to_ops,
            commands: f.commands,
            function_permission_level: f.function_permission_level,
            log: crate::config::log::settings(f.log)?,
            crash_report_dir: PathBuf::from(f.crash_report_dir),
            max_tick_time: admin::max_tick_time(f.max_tick_time_ms)?,
            metrics: admin::metrics(&f.metrics)?,
            otlp: crate::config::otlp::settings(f.otlp)?,
            rcon: admin::rcon(f.rcon)?,
            management: crate::config::management::settings(f.management)?,
            http: crate::config::http::settings(&f.http)?,
            query: crate::config::query::settings(&f.query, f.port)?,
            forwarding: crate::config::forwarding::settings(f.forwarding)?,
            plugin_limits: limits::limits(&f.plugin_limits)?,
            reload: crate::config::reload::settings(&f.plugin_reload)?,
            backup,
            worlds,
            templates: templates::settings(f.templates)?,
            plugins: plugins::settings(f.plugins, f.mode)?,
            events: crate::config::events::settings(f.events)?,
            database: crate::config::database::settings(f.database, |name| {
                std::env::var(name).ok()
            })?,
            service: crate::config::service::settings(f.service)?,
            tick_length: Duration::from_millis(50),
            replay: crate::config::replay::settings(f.replay),
            regions: crate::config::regions::settings(&f.regions, &f.tick)?,
            source: None,
            server_properties: None,
            upgraded_from: None,
        })
    }
}
