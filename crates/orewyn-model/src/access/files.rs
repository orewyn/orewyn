//! The vanilla formats of the four files.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::time::{file_time, iso_from_file, now, passed};
use super::{BanBy, Lists};
use crate::management::{BanRecord, IpBanRecord, ManagedPlayer, OperatorRecord};

/// Why a list was not read or written.
#[derive(Debug, thiserror::Error)]
pub enum AccessError {
    /// The file system refused.
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The file is not in the vanilla format.
    #[error("{path}: {reason}")]
    Format {
        /// The file.
        path: PathBuf,
        /// Why.
        reason: String,
    },
}

/// Where the four files are.
#[derive(Debug, Clone)]
pub struct AccessFiles {
    /// `ops.json`.
    pub ops: PathBuf,
    /// `whitelist.json`.
    pub whitelist: PathBuf,
    /// `banned-players.json`.
    pub banned_players: PathBuf,
    /// `banned-ips.json`.
    pub banned_ips: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Operator {
    pub(super) uuid: Uuid,
    #[serde(default)]
    pub(super) name: String,
    pub(super) level: u8,
    #[serde(default, rename = "bypassesPlayerLimit")]
    pub(super) bypasses_player_limit: bool,
}

impl Operator {
    pub(super) fn new(uuid: Uuid, name: &str, level: u8) -> Self {
        Self {
            uuid,
            name: name.to_owned(),
            level,
            bypasses_player_limit: false,
        }
    }

    pub(super) fn from_record(o: OperatorRecord) -> Self {
        Self {
            uuid: o.player.id,
            name: o.player.name,
            level: o.permission_level,
            bypasses_player_limit: o.bypasses_player_limit,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Player {
    pub(super) uuid: Uuid,
    #[serde(default)]
    pub(super) name: String,
}

fn forever() -> String {
    "forever".to_owned()
}

/// What a ban of a player and of an address share.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct BanEntry {
    #[serde(default)]
    created: String,
    #[serde(default)]
    source: String,
    #[serde(default = "forever")]
    expires: String,
    #[serde(default)]
    pub(super) reason: String,
}

impl BanEntry {
    fn new(by: BanBy<'_>) -> Self {
        Self {
            created: now(),
            source: by.source.to_owned(),
            expires: forever(),
            reason: by.reason.to_owned(),
        }
    }

    /// A ban that the management protocol gave; `expires` is ISO 8601.
    fn given(source: String, reason: String, expires: Option<&str>) -> Self {
        Self {
            created: now(),
            source,
            expires: expires.and_then(file_time).unwrap_or_else(forever),
            reason,
        }
    }

    /// Whether the ban has not run out.
    pub(super) fn active(&self) -> bool {
        !passed(&self.expires)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Ban {
    uuid: Uuid,
    #[serde(default)]
    pub(super) name: String,
    #[serde(flatten)]
    pub(super) entry: BanEntry,
}

impl Ban {
    pub(super) fn new(uuid: Uuid, name: &str, by: BanBy<'_>) -> Self {
        Self {
            uuid,
            name: name.to_owned(),
            entry: BanEntry::new(by),
        }
    }

    pub(super) fn record(&self) -> BanRecord {
        BanRecord {
            player: ManagedPlayer {
                id: self.uuid,
                name: self.name.clone(),
            },
            reason: self.entry.reason.clone(),
            source: self.entry.source.clone(),
            expires: iso_from_file(&self.entry.expires),
        }
    }

    pub(super) fn from_record(b: BanRecord) -> Self {
        Self {
            uuid: b.player.id,
            name: b.player.name,
            entry: BanEntry::given(b.source, b.reason, b.expires.as_deref()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct IpBan {
    pub(super) ip: String,
    #[serde(flatten)]
    pub(super) entry: BanEntry,
}

impl IpBan {
    pub(super) fn new(ip: IpAddr, by: BanBy<'_>) -> Self {
        Self {
            ip: ip.to_string(),
            entry: BanEntry::new(by),
        }
    }

    /// `ip` is the parsed address, which the lists are keyed by.
    pub(super) fn record(&self, ip: IpAddr) -> IpBanRecord {
        IpBanRecord {
            ip,
            reason: self.entry.reason.clone(),
            source: self.entry.source.clone(),
            expires: iso_from_file(&self.entry.expires),
        }
    }

    pub(super) fn from_record(b: IpBanRecord) -> Self {
        Self {
            ip: b.ip.to_string(),
            entry: BanEntry::given(b.source, b.reason, b.expires.as_deref()),
        }
    }
}

fn read_list<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>, AccessError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(AccessError::Io {
                path: path.to_owned(),
                source,
            });
        }
    };
    serde_json::from_str(&text).map_err(|e| AccessError::Format {
        path: path.to_owned(),
        reason: e.to_string(),
    })
}

/// Writes through a temporary file, so that a crash keeps the old list. A
/// list that is empty and has no file yet makes none.
fn write_list<T: Serialize>(path: &Path, list: &[&T]) -> Result<(), AccessError> {
    if list.is_empty() && !path.exists() {
        return Ok(());
    }
    let io = |source| AccessError::Io {
        path: path.to_owned(),
        source,
    };
    let text = serde_json::to_string_pretty(list).map_err(|e| AccessError::Format {
        path: path.to_owned(),
        reason: e.to_string(),
    })?;
    let tmp = path.with_extension("json.new");
    std::fs::write(&tmp, text).map_err(io)?;
    std::fs::rename(&tmp, path).map_err(io)
}

impl AccessFiles {
    pub(super) fn read(&self) -> Result<Lists, AccessError> {
        let ops: Vec<Operator> = read_list(&self.ops)?;
        if let Some(o) = ops.iter().find(|o| o.level > 4) {
            return Err(AccessError::Format {
                path: self.ops.clone(),
                reason: format!(
                    "the operator {} has level {}; a level is 0 to 4",
                    o.uuid, o.level
                ),
            });
        }
        let ips: Vec<IpBan> = read_list(&self.banned_ips)?;
        let banned_ips = ips
            .into_iter()
            .map(|b| {
                let ip = b.ip.parse().map_err(|_| AccessError::Format {
                    path: self.banned_ips.clone(),
                    reason: format!("`{}` is not an address", b.ip),
                })?;
                Ok((ip, b))
            })
            .collect::<Result<BTreeMap<IpAddr, IpBan>, AccessError>>()?;
        Ok(Lists {
            ops: ops.into_iter().map(|o| (o.uuid, o)).collect(),
            whitelist: read_list::<Player>(&self.whitelist)?
                .into_iter()
                .map(|p| (p.uuid, p))
                .collect(),
            banned: read_list::<Ban>(&self.banned_players)?
                .into_iter()
                .map(|b| (b.uuid, b))
                .collect(),
            banned_ips,
            whitelist_on: false,
        })
    }

    pub(super) fn write(&self, l: &Lists) -> Result<(), AccessError> {
        write_list(&self.ops, &l.ops.values().collect::<Vec<_>>())?;
        write_list(&self.whitelist, &l.whitelist.values().collect::<Vec<_>>())?;
        write_list(&self.banned_players, &l.banned.values().collect::<Vec<_>>())?;
        write_list(&self.banned_ips, &l.banned_ips.values().collect::<Vec<_>>())
    }
}
