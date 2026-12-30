//! A banned player or address, as vanilla's files hold it.

use std::net::IpAddr;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::BanBy;
use super::time::{file_time, file_time_passed, iso_from_file, stamp};
use crate::model::management::{BanRecord, IpBanRecord, ManagedPlayer};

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
    fn new(by: BanBy<'_>, now: SystemTime) -> Self {
        Self {
            created: stamp(now),
            source: by.source.to_owned(),
            expires: forever(),
            reason: by.reason.to_owned(),
        }
    }

    /// A ban that the management protocol gave; `expires` is ISO 8601.
    fn given(source: String, reason: String, expires: Option<&str>, now: SystemTime) -> Self {
        Self {
            created: stamp(now),
            source,
            expires: expires.and_then(file_time).unwrap_or_else(forever),
            reason,
        }
    }

    /// Whether the ban has not run out.
    pub(super) fn active(&self, now: SystemTime) -> bool {
        !file_time_passed(now, &self.expires)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Ban {
    pub(super) uuid: Uuid,
    #[serde(default)]
    pub(super) name: String,
    #[serde(flatten)]
    pub(super) entry: BanEntry,
}

impl Ban {
    pub(super) fn new(uuid: Uuid, name: &str, by: BanBy<'_>, now: SystemTime) -> Self {
        Self {
            uuid,
            name: name.to_owned(),
            entry: BanEntry::new(by, now),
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

    pub(super) fn from_record(b: BanRecord, now: SystemTime) -> Self {
        Self {
            uuid: b.player.id,
            name: b.player.name,
            entry: BanEntry::given(b.source, b.reason, b.expires.as_deref(), now),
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
    pub(super) fn new(ip: IpAddr, by: BanBy<'_>, now: SystemTime) -> Self {
        Self {
            ip: ip.to_string(),
            entry: BanEntry::new(by, now),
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

    pub(super) fn from_record(b: IpBanRecord, now: SystemTime) -> Self {
        Self {
            ip: b.ip.to_string(),
            entry: BanEntry::given(b.source, b.reason, b.expires.as_deref(), now),
        }
    }
}
