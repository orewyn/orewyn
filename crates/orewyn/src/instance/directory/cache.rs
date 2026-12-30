//! Vanilla's `usercache.json`: the players seen, the last one first. A name
//! can move to another account, so an entry lasts a month.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::clock::{Clock as _, SystemClock};
use crate::model::ManagedPlayer;
use crate::model::access::{file_time_in, file_time_passed};

/// As vanilla.
const MAX_ENTRIES: usize = 1000;
const LIFETIME_SECONDS: i64 = 30 * 86_400;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    name: String,
    uuid: Uuid,
    expires_on: String,
}

#[derive(Debug, Clone)]
pub(super) struct UserCache {
    path: PathBuf,
    entries: Vec<Entry>,
    /// Whether a player was added since the file was read.
    pub(super) changed: bool,
}

impl UserCache {
    /// Reads the file. A file that cannot be read is an empty cache, which the
    /// next player replaces.
    pub(super) fn read(path: &Path) -> Self {
        let entries = match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e.to_string()),
        };
        let entries = entries.unwrap_or_else(|why| {
            tracing::warn!(
                file.path = %path.display(),
                exception.message = %why,
                "the user cache starts empty"
            );
            Vec::new()
        });
        Self {
            path: path.to_owned(),
            entries,
            changed: false,
        }
    }

    pub(super) fn get(&self, name: &str) -> Option<ManagedPlayer> {
        self.entries
            .iter()
            .find(|e| {
                e.name.eq_ignore_ascii_case(name)
                    && !file_time_passed(SystemClock.wall(), &e.expires_on)
            })
            .map(|e| ManagedPlayer {
                id: e.uuid,
                name: e.name.clone(),
            })
    }

    pub(super) fn add(&mut self, player: ManagedPlayer) {
        // The name and the account each have one entry: the newest.
        self.entries
            .retain(|e| e.uuid != player.id && !e.name.eq_ignore_ascii_case(&player.name));
        let entry = Entry {
            name: player.name,
            uuid: player.id,
            expires_on: file_time_in(SystemClock.wall(), LIFETIME_SECONDS),
        };
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_ENTRIES);
        self.changed = true;
    }

    /// Writes through a temporary file, so that a crash keeps the old cache.
    pub(super) fn write(&self) -> std::io::Result<()> {
        let text = serde_json::to_string(&self.entries)?;
        let new = self.path.with_extension("json.new");
        std::fs::write(&new, text)?;
        std::fs::rename(&new, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(n: u128) -> ManagedPlayer {
        ManagedPlayer {
            id: Uuid::from_u128(n),
            name: format!("p{n}"),
        }
    }

    #[test]
    fn the_cache_has_a_limit_and_entries_end() {
        let mut cache = UserCache::read(Path::new("no-such-usercache.json"));
        for n in 0..=1000 {
            cache.add(player(n));
        }
        assert_eq!(cache.entries.len(), MAX_ENTRIES);
        assert_eq!(cache.get("P1000"), Some(player(1000)));
        assert_eq!(cache.get("p0"), None, "the oldest made room");
        cache.entries[0].expires_on = "2000-01-01 00:00:00 +0000".to_owned();
        assert_eq!(cache.get("p1000"), None);
    }
}
