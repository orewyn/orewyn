//! Typed settings, checked once when the file is read.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use crate::config::admin::{self, RconSettings};
use crate::config::commands::BroadcastToOps;
use crate::config::file::ConfigFile;
use crate::config::limits::{self, PluginLimits};
use crate::config::network::positive;
use crate::config::plugins::{self, PluginSettings};
use crate::config::templates::{self, TemplateSettings};
use crate::config::worlds::{self, WorldSettings};

/// Why the config could not be read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// The file could not be read.
    #[error("could not read {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// A new file with the defaults could not be written.
    #[error("could not create {path}: {source}")]
    Write {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The file is not valid TOML or has an unknown key.
    #[error("invalid config: {0}")]
    Parse(#[from] toml::de::Error),
    /// A value is not allowed.
    #[error("invalid value for `{key}`: {reason}")]
    Value {
        /// The key.
        key: &'static str,
        /// Why.
        reason: String,
    },
}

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
    /// The `mode` key and the `[cluster]` table.
    pub cluster: crate::config::cluster::Cluster,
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
    pub max_logins_per_address_per_minute: u32,
    pub services_discovery_url: String,
    pub session_timeout: Duration,
    pub data_dir: PathBuf,
    pub ops_file: PathBuf,
    pub whitelist_file: PathBuf,
    pub banned_players_file: PathBuf,
    pub banned_ips_file: PathBuf,
    /// The players seen and looked up, for commands that name them.
    pub pregenerate_file: PathBuf,
    pub user_cache_file: PathBuf,
    pub white_list: bool,
    /// Whose commands outside the game the operators hear of.
    pub broadcast_to_ops: BroadcastToOps,
    pub commands: crate::config::commands::CommandsFile,
    pub log: crate::config::log::LogSettings,
    pub crash_report_dir: PathBuf,
    /// Longest one tick may run before the process ends; `None` for no limit.
    pub max_tick_time: Option<Duration>,
    /// Where the metrics endpoint listens, when it is on.
    pub metrics: Option<SocketAddr>,
    pub rcon: Option<RconSettings>,
    /// The management protocol, when it is on.
    pub management: Option<crate::config::management::ManagementSettings>,
    /// Where the HTTP listener of the plugins listens, when it is on.
    pub http: Option<SocketAddr>,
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
    pub replay: crate::config::replay::ReplaySettings,
    pub regions: crate::config::regions::RegionSettings,
    /// The file that the config was read from; `None` for text or defaults.
    pub source: Option<PathBuf>,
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

impl Config {
    /// Checks a parsed file.
    ///
    /// # Errors
    ///
    /// Fails on a bad value.
    pub fn from_file(f: ConfigFile) -> Result<Self, ConfigError> {
        let ip: IpAddr = f
            .bind
            .parse()
            .map_err(|_| value("bind", format!("{:?} is not an IP address", f.bind)))?;
        let compression = compression(f.compression_threshold)?;
        if f.commands.permissions.values().any(|l| *l > 4) {
            return Err(value("commands.permissions", "a level is 0 to 4"));
        }
        if f.enforce_secure_chat {
            return Err(value(
                "enforce-secure-chat",
                "orewyn sends chat as unsigned messages and cannot require signed chat",
            ));
        }
        crate::config::network::check(&f)?;
        let join = crate::config::join::settings(&f.join)?;
        Ok(Self {
            cluster: crate::config::cluster::settings(&f)?,
            bind: SocketAddr::new(ip, f.port),
            motd: f.motd,
            favicon: (!f.favicon.is_empty()).then(|| PathBuf::from(f.favicon)),
            max_players: f.max_players,
            mode: if f.online_mode {
                Mode::Online
            } else {
                Mode::Offline
            },
            compression,
            allow_transfers: f.allow_transfers,
            join,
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
            max_logins_per_address_per_minute: f.max_logins_per_address_per_minute,
            services_discovery_url: f.services_discovery_url,
            session_timeout: Duration::from_millis(f.session_timeout_ms),
            data_dir: PathBuf::from(f.data_dir),
            ops_file: PathBuf::from(f.ops_file),
            whitelist_file: PathBuf::from(f.whitelist_file),
            banned_players_file: PathBuf::from(f.banned_players_file),
            banned_ips_file: PathBuf::from(f.banned_ips_file),
            pregenerate_file: PathBuf::from(f.pregenerate_file),
            user_cache_file: PathBuf::from(f.user_cache_file),
            white_list: f.white_list,
            broadcast_to_ops: BroadcastToOps {
                console: f.broadcast_console_to_ops,
                rcon: f.broadcast_rcon_to_ops,
            },
            commands: f.commands,
            log: crate::config::log::settings(f.log)?,
            crash_report_dir: PathBuf::from(f.crash_report_dir),
            max_tick_time: admin::max_tick_time(f.max_tick_time_ms)?,
            metrics: admin::metrics(&f.metrics)?,
            rcon: admin::rcon(f.rcon)?,
            management: crate::config::management::settings(f.management)?,
            http: crate::config::http::settings(&f.http)?,
            query: crate::config::query::settings(&f.query, f.port)?,
            forwarding: crate::config::forwarding::settings(f.forwarding)?,
            plugin_limits: limits::limits(&f.plugin_limits)?,
            reload: crate::config::reload::settings(&f.plugin_reload)?,
            worlds: worlds::settings(f.worlds)?,
            templates: templates::settings(f.templates)?,
            plugins: plugins::settings(f.plugins, f.mode)?,
            events: crate::config::events::settings(f.events)?,
            database: crate::config::database::settings(f.database, |name| {
                std::env::var(name).ok()
            })?,
            replay: crate::config::replay::settings(f.replay),
            regions: crate::config::regions::settings(&f.regions, &f.tick)?,
            source: None,
        })
    }
}

fn compression(threshold: i32) -> Result<Compression, ConfigError> {
    if threshold == -1 {
        return Ok(Compression::Off);
    }
    u32::try_from(threshold)
        .map(Compression::Threshold)
        .map_err(|_| value("compression-threshold", "must be -1 or at least 0"))
}
