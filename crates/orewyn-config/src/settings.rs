//! Typed settings, checked once when the file is read.

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::admin::{self, RconSettings};
use crate::file::ConfigFile;
use crate::limits::{self, PluginLimits};
use crate::plugins::{self, PluginSettings};
use crate::templates::{self, TemplateSettings};
use crate::worlds::{self, WorldSettings};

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
    pub compression: Compression,
    pub allow_transfers: bool,
    pub max_connections: usize,
    pub max_connections_per_address: usize,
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
    pub white_list: bool,
    pub commands: crate::commands::CommandsFile,
    pub crash_report_dir: PathBuf,
    /// Where the metrics endpoint listens, when it is on.
    pub metrics: Option<SocketAddr>,
    pub rcon: Option<RconSettings>,
    /// The management protocol, when it is on.
    pub management: Option<crate::management::ManagementSettings>,
    /// Where the HTTP listener of the plugins listens, when it is on.
    pub http: Option<SocketAddr>,
    /// Where the Query protocol is answered, when it is on.
    pub query: Option<SocketAddr>,
    pub forwarding: crate::forwarding::Forwarding,
    pub worlds: WorldSettings,
    pub templates: TemplateSettings,
    pub plugins: PluginSettings,
    pub plugin_limits: PluginLimits,
    pub reload: crate::reload::ReloadSettings,
    pub events: crate::events::EventSettings,
    pub database: crate::database::DatabaseSettings,
    pub replay: crate::replay::ReplaySettings,
    pub regions: crate::regions::RegionSettings,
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

fn positive(key: &'static str, n: u32) -> Result<usize, ConfigError> {
    if n == 0 {
        return Err(value(key, "must be at least 1"));
    }
    usize::try_from(n).map_err(|_| value(key, "too large"))
}

impl Config {
    /// Reads and checks a config file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, is not valid TOML, or has a bad value.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_owned(),
            source,
        })?;
        let mut config = Self::from_toml(&text)?;
        config.source = Some(path.to_owned());
        Ok(config)
    }

    /// Parses and checks TOML text.
    ///
    /// # Errors
    ///
    /// Fails if the text is not valid TOML or has a bad value.
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        Self::from_file(toml::from_str(text)?)
    }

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
        let compression = match f.compression_threshold {
            -1 => Compression::Off,
            n => Compression::Threshold(
                u32::try_from(n)
                    .map_err(|_| value("compression-threshold", "must be -1 or at least 0"))?,
            ),
        };
        if f.commands.permissions.values().any(|l| *l > 4) {
            return Err(value("commands.permissions", "a level is 0 to 4"));
        }
        if f.enforce_secure_chat {
            return Err(value(
                "enforce-secure-chat",
                "orewyn sends chat as unsigned messages and cannot require signed chat",
            ));
        }
        crate::network::check(&f)?;
        Ok(Self {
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
            max_connections: positive("max-connections", f.max_connections)?,
            max_connections_per_address: positive(
                "max-connections-per-address",
                f.max_connections_per_address,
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
            white_list: f.white_list,
            commands: f.commands,
            crash_report_dir: PathBuf::from(f.crash_report_dir),
            metrics: admin::metrics(&f.metrics)?,
            rcon: admin::rcon(f.rcon)?,
            management: crate::management::settings(f.management)?,
            http: crate::http::settings(&f.http)?,
            query: crate::query::settings(&f.query, f.port)?,
            forwarding: crate::forwarding::settings(f.forwarding)?,
            plugin_limits: limits::limits(&f.plugin_limits)?,
            reload: crate::reload::settings(&f.plugin_reload)?,
            worlds: worlds::settings(f.worlds)?,
            templates: templates::settings(f.templates)?,
            plugins: plugins::settings(f.plugins)?,
            events: crate::events::settings(f.events)?,
            database: crate::database::settings(f.database, |name| std::env::var(name).ok())?,
            replay: crate::replay::settings(f.replay),
            regions: crate::regions::settings(&f.regions, &f.tick)?,
            source: None,
        })
    }
}
