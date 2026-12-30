//! The checks of the network keys: waits that cannot be zero and a session
//! service that is reached over TLS
//! ([ADR-0116](../../../docs/adr/ADR-0116-security-standards-and-their-guard-rails.md)).

use std::net::IpAddr;

use crate::config::file::ConfigFile;
use crate::config::settings::{ConfigError, value};

/// Checks the timeouts, the packet rate, the discovery URL and what no instance
/// can start with.
pub(crate) fn check(f: &ConfigFile) -> Result<(), ConfigError> {
    refuse_unsupported(f)?;
    // A wait of zero ends at once, and a keep-alive interval of zero cannot be timed.
    for (key, ms) in [
        ("keep-alive-interval-ms", f.keep_alive_interval_ms),
        ("login-timeout-ms", f.login_timeout_ms),
        ("pre-play-timeout-ms", f.pre_play_timeout_ms),
        ("session-timeout-ms", f.session_timeout_ms),
    ] {
        if ms == 0 {
            return Err(value(key, "must be at least 1"));
        }
    }
    if f.keep_alive_timeout_ms <= f.keep_alive_interval_ms {
        return Err(value(
            "keep-alive-timeout-ms",
            "must be longer than keep-alive-interval-ms",
        ));
    }
    if f.pre_play_timeout_ms < f.login_timeout_ms {
        return Err(value(
            "pre-play-timeout-ms",
            "must be at least login-timeout-ms",
        ));
    }
    if f.max_packets_per_second == 0 {
        return Err(value("max-packets-per-second", "must be at least 1"));
    }
    if f.max_logins_per_address_per_minute == 0 {
        return Err(value(
            "max-logins-per-address-per-minute",
            "must be at least 1",
        ));
    }
    discovery_url(&f.services_discovery_url)
}

/// The session check proves who a player is, so its answers must come over
/// TLS. Plain `http` is for a stub on the same machine only.
fn discovery_url(url: &str) -> Result<(), ConfigError> {
    if url.starts_with("https://") {
        return Ok(());
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return Err(value("services-discovery-url", "must be an https URL"));
    };
    if is_loopback(host_of(rest)) {
        return Ok(());
    }
    Err(value(
        "services-discovery-url",
        "must be https; http is accepted only for a loopback address",
    ))
}

/// The host of a URL without its scheme: up to the port, path or query.
fn host_of(rest: &str) -> &str {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // No user name: `http://127.0.0.1@example.com/` is not loopback.
    if authority.contains('@') {
        return "";
    }
    match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    }
}

/// Whether a host is this machine: `localhost` or a loopback address.
#[must_use]
pub fn is_loopback(host: &str) -> bool {
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// A count that cannot be zero.
pub(crate) fn positive(key: &'static str, n: u32) -> Result<usize, ConfigError> {
    if n == 0 {
        return Err(value(key, "must be at least 1"));
    }
    usize::try_from(n).map_err(|_| value(key, "too large"))
}

/// The values that no instance can start with, which no other check covers.
fn refuse_unsupported(f: &ConfigFile) -> Result<(), ConfigError> {
    if f.commands.permissions.values().any(|l| *l > 4) {
        return Err(value("commands.permissions", "a level is 0 to 4"));
    }
    if f.function_permission_level > 4 {
        return Err(value("function-permission-level", "a level is 0 to 4"));
    }
    Ok(())
}

/// The compression that `compression-threshold` asks for.
pub(crate) fn compression(threshold: i32) -> Result<Compression, ConfigError> {
    if threshold == -1 {
        return Ok(Compression::Off);
    }
    u32::try_from(threshold)
        .map(Compression::Threshold)
        .map_err(|_| value("compression-threshold", "must be -1 or at least 0"))
}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    fn refused(toml: &str) -> bool {
        Config::from_toml(toml).is_err()
    }

    #[test]
    fn the_session_service_is_reached_over_tls() {
        assert!(refused(
            "services-discovery-url = \"http://example.com/doc\""
        ));
        assert!(refused(
            "services-discovery-url = \"http://127.0.0.1@example.com/doc\""
        ));
        assert!(refused(
            "services-discovery-url = \"http://localhost.example.com/doc\""
        ));
        assert!(refused("services-discovery-url = \"ftp://example.com\""));
        for ok in [
            "https://example.com/doc",
            "http://127.0.0.1:8080/doc",
            "http://localhost/doc",
            "http://[::1]:9/doc",
        ] {
            assert!(
                !refused(&format!("services-discovery-url = \"{ok}\"")),
                "{ok}"
            );
        }
    }

    #[test]
    fn a_wait_of_zero_is_refused() {
        for key in [
            "keep-alive-interval-ms",
            "login-timeout-ms",
            "pre-play-timeout-ms",
            "session-timeout-ms",
            "max-packets-per-second",
            "max-logins-per-address-per-minute",
        ] {
            assert!(refused(&format!("{key} = 0")), "{key}");
        }
    }

    #[test]
    fn the_total_wait_is_not_shorter_than_one_step() {
        assert!(refused(
            "login-timeout-ms = 5000\npre-play-timeout-ms = 4000"
        ));
        assert!(!refused(
            "login-timeout-ms = 5000\npre-play-timeout-ms = 5000"
        ));
    }
}

/// Packet compression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    /// No compression.
    Off,
    /// Compress packets of at least this many bytes.
    Threshold(u32),
}

/// What happens to a player who joined Mojang from another address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyConnections {
    /// The address is not compared.
    Allowed,
    /// The session check compares it, as `prevent-proxy-connections` asks.
    Prevented,
}

pub(crate) fn proxy_connections(prevent: bool) -> ProxyConnections {
    if prevent {
        ProxyConnections::Prevented
    } else {
        ProxyConnections::Allowed
    }
}
