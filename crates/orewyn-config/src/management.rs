//! The `[management]` table: the vanilla Minecraft Server Management Protocol.
//! It is off by default, binds to localhost and uses TLS
//! ([ADR-0253](../../../docs/adr/ADR-0253-the-management-protocol.md)).

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::plugins::bad;
use crate::config::settings::ConfigError;

/// Characters of a secret, as in vanilla.
pub const SECRET_LENGTH: usize = 40;

/// Whether `secret` has the form of a management secret.
#[must_use]
pub fn is_management_secret(secret: &str) -> bool {
    secret.len() == SECRET_LENGTH && secret.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The `[management]` table as written.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct ManagementFile {
    /// Accept management clients.
    pub enabled: bool,
    /// IP address to listen on.
    pub bind: String,
    /// TCP port.
    pub port: u16,
    /// The secret; empty when the environment or a file holds it.
    pub secret: String,
    /// A file with the secret.
    pub secret_file: String,
    /// The `Origin` values that a browser may send.
    pub allowed_origins: Vec<String>,
    /// Encrypt the connection.
    pub tls: bool,
    /// The certificate chain, in PEM.
    pub tls_certificate: String,
    /// The private key, in PEM.
    pub tls_key: String,
    /// Seconds between two status heartbeats; 0 for none.
    pub status_heartbeat_interval: u32,
}

impl Default for ManagementFile {
    fn default() -> Self {
        Self {
            enabled: false,
            bind: "127.0.0.1".to_owned(),
            port: 25585,
            secret: String::new(),
            secret_file: String::new(),
            allowed_origins: Vec::new(),
            tls: true,
            tls_certificate: String::new(),
            tls_key: String::new(),
            status_heartbeat_interval: 0,
        }
    }
}

impl fmt::Debug for ManagementFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ManagementFile")
            .field("enabled", &self.enabled)
            .field("bind", &self.bind)
            .field("port", &self.port)
            .field("secret", &"<redacted>")
            .field("secret_file", &self.secret_file)
            .field("allowed_origins", &self.allowed_origins)
            .field("tls", &self.tls)
            .field("tls_certificate", &self.tls_certificate)
            .field("tls_key", &self.tls_key)
            .field("status_heartbeat_interval", &self.status_heartbeat_interval)
            .finish()
    }
}

/// The PEM files of TLS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsFiles {
    /// The certificate chain.
    pub certificate: PathBuf,
    /// The private key.
    pub key: PathBuf,
}

/// Where the management protocol listens and whom it lets in.
#[derive(Clone, PartialEq, Eq)]
pub struct ManagementSettings {
    /// Listen address.
    pub bind: SocketAddr,
    /// The secret, when the config holds it.
    pub secret: Option<String>,
    /// The file with the secret.
    pub secret_file: Option<PathBuf>,
    /// The `Origin` values that a browser may send.
    pub allowed_origins: Vec<String>,
    /// `None` when TLS is off.
    pub tls: Option<TlsFiles>,
    /// Seconds between two status heartbeats; 0 for none.
    pub status_heartbeat_interval: i32,
}

impl fmt::Debug for ManagementSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ManagementSettings")
            .field("bind", &self.bind)
            .field("secret", &"<redacted>")
            .field("secret_file", &self.secret_file)
            .field("allowed_origins", &self.allowed_origins)
            .field("tls", &self.tls)
            .field("status_heartbeat_interval", &self.status_heartbeat_interval)
            .finish()
    }
}

fn path(value: String) -> Option<PathBuf> {
    (!value.is_empty()).then(|| PathBuf::from(value))
}

fn tls(f: &ManagementFile) -> Result<Option<TlsFiles>, ConfigError> {
    if !f.tls {
        return Ok(None);
    }
    let needed = "TLS is on: set management.tls-certificate and management.tls-key to PEM \
                  files, or set management.tls = false";
    Ok(Some(TlsFiles {
        certificate: path(f.tls_certificate.clone())
            .ok_or_else(|| bad("management.tls-certificate", needed))?,
        key: path(f.tls_key.clone()).ok_or_else(|| bad("management.tls-key", needed))?,
    }))
}

pub(crate) fn settings(f: ManagementFile) -> Result<Option<ManagementSettings>, ConfigError> {
    let bind = crate::config::admin::address("management.bind", &f.bind, f.port)?;
    if !f.enabled {
        return Ok(None);
    }
    if !f.secret.is_empty() && !is_management_secret(&f.secret) {
        let why = format!("the secret is {SECRET_LENGTH} letters and digits");
        return Err(bad("management.secret", &why));
    }
    let tls = tls(&f)?;
    let status_heartbeat_interval = i32::try_from(f.status_heartbeat_interval).map_err(|_| {
        bad(
            "management.status-heartbeat-interval",
            "at most 2147483647 seconds",
        )
    })?;
    Ok(Some(ManagementSettings {
        bind,
        secret: (!f.secret.is_empty()).then_some(f.secret),
        secret_file: path(f.secret_file),
        allowed_origins: f.allowed_origins,
        tls,
        status_heartbeat_interval,
    }))
}

/// The keys of the table, a group of [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "management.enabled",
        doc: "Serve the Minecraft Server Management Protocol: JSON-RPC 2.0 over WebSocket (vanilla: `management-server-enabled`).",
    },
    Key {
        name: "management.bind",
        doc: "IP address of the management protocol (vanilla: `management-server-host`).",
    },
    Key {
        name: "management.port",
        doc: "TCP port of the management protocol (vanilla: `management-server-port`, which defaults to a random port).",
    },
    Key {
        name: "management.secret",
        doc: "The secret that a client sends: 40 letters and digits (vanilla: `management-server-secret`). `OREWYN_MANAGEMENT_SECRET` wins over it, and `management.secret-file` is read when both are empty. The instance does not start without a secret. It is redacted from logs and crash reports.",
    },
    Key {
        name: "management.secret-file",
        doc: "A file with the secret.",
    },
    Key {
        name: "management.allowed-origins",
        doc: "The `Origin` values that a browser may send with the secret in `Sec-WebSocket-Protocol` (vanilla: `management-server-allowed-origins`). Empty lets no browser in. A client that sends `Authorization: Bearer` is not checked, as in vanilla.",
    },
    Key {
        name: "management.tls",
        doc: "Encrypt the connection with TLS (vanilla: `management-server-tls-enabled`).",
    },
    Key {
        name: "management.tls-certificate",
        doc: "The certificate chain, a PEM file. Needed when `management.tls` is on.",
    },
    Key {
        name: "management.tls-key",
        doc: "The private key of the certificate, a PEM file.",
    },
    Key {
        name: "management.status-heartbeat-interval",
        doc: "Seconds between two `server/status` notifications; 0 sends none (vanilla: `status-heartbeat-interval`). A client can change it until the instance stops.",
    },
];

#[cfg(test)]
mod tests {
    use crate::config::Config;

    fn error(table: &str) -> String {
        Config::from_toml(&format!("[management]\n{table}"))
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn tls_without_a_certificate_says_what_to_set() {
        let error = error("enabled = true\n");
        for word in ["tls-certificate", "tls-key", "management.tls = false"] {
            assert!(error.contains(word), "{error}");
        }
    }

    #[test]
    fn a_secret_has_40_letters_and_digits() {
        for secret in ["short", &"-".repeat(40)] {
            let table = format!("enabled = true\ntls = false\nsecret = \"{secret}\"\n");
            assert!(error(&table).contains("40 letters and digits"));
        }
    }

    #[test]
    fn debug_hides_the_secret() {
        let secret = "a".repeat(40);
        let text = format!("[management]\nenabled = true\ntls = false\nsecret = \"{secret}\"\n");
        let config = Config::from_toml(&text).unwrap();
        assert!(!format!("{:?}", config.management).contains(&secret));
    }
}
