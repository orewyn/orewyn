//! Who is an operator, who is banned and who is on the whitelist, in the
//! vanilla files `ops.json`, `banned-players.json`, `banned-ips.json` and
//! `whitelist.json` ([ADR-0156](../../../../docs/adr/ADR-0156-the-access-lists.md)).
//!
//! One store serves the login check of the edge and the commands of the
//! kernel. A change is written to its file at once.

mod bans;
mod files;
mod login;
mod notices;
mod plugins;
#[cfg(test)]
mod property_tests;
mod records;
mod shared;
mod time;

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use uuid::Uuid;

use crate::clock::SharedClock;
use crate::model::{LiveSettings, Setting};

use bans::{Ban, IpBan};
pub use files::{AccessError, AccessFiles};
use files::{Operator, Player};
pub use login::{BanBy, Refusal};
pub use notices::{Change, Notices};
pub use shared::{NotShared, SHARED, SharedEntry};
pub use time::{file_time_in, file_time_passed, iso_time, parse_iso_time};

#[derive(Debug, Clone, Default)]
struct Lists {
    ops: BTreeMap<Uuid, Operator>,
    whitelist: BTreeMap<Uuid, Player>,
    banned: BTreeMap<Uuid, Ban>,
    banned_ips: BTreeMap<IpAddr, IpBan>,
}

/// The access lists of an instance.
#[derive(Debug, Default)]
pub struct Access {
    /// Times the bans.
    clock: SharedClock,
    files: Option<AccessFiles>,
    lists: RwLock<Lists>,
    notices: Notices,
    /// Holds whether the whitelist is on.
    live: Arc<LiveSettings>,
    /// Where the changes go that the cluster shares.
    shared: Mutex<Option<tokio::sync::mpsc::Sender<Vec<SharedEntry>>>>,
    /// The plugins of the instance.
    plugins: Mutex<plugins::Board>,
}

impl Access {
    /// Reads the four files. A missing file is an empty list.
    ///
    /// # Errors
    ///
    /// A file cannot be read or is not in the vanilla format.
    pub fn load(files: AccessFiles, live: Arc<LiveSettings>) -> Result<Self, AccessError> {
        let lists = files.read()?;
        Ok(Self {
            clock: SharedClock::default(),
            files: Some(files),
            lists: RwLock::new(lists),
            notices: Notices::default(),
            live,
            shared: Mutex::default(),
            plugins: Mutex::default(),
        })
    }

    /// The same lists with the bans timed by `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: SharedClock) -> Self {
        self.clock = clock;
        self
    }

    /// The same lists with no files behind them: changes are not written.
    #[must_use]
    pub fn detached(&self) -> Self {
        Self {
            clock: self.clock.clone(),
            files: None,
            lists: RwLock::new(self.read(Clone::clone)),
            notices: Notices::default(),
            live: Arc::new(self.live.detached()),
            shared: Mutex::default(),
            plugins: Mutex::default(),
        }
    }

    fn read<T>(&self, f: impl FnOnce(&Lists) -> T) -> T {
        f(&self.lists.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Where the changes are told.
    #[must_use]
    pub const fn notices(&self) -> &Notices {
        &self.notices
    }

    /// The operator level, 0 for a player who is no operator.
    #[must_use]
    pub fn level(&self, player: Uuid) -> u8 {
        self.read(|l| l.ops.get(&player).map_or(0, |o| o.level))
    }

    /// Whether the player joins a full instance: the `bypassesPlayerLimit` of
    /// their entry, whatever its level.
    #[must_use]
    pub fn bypasses_player_limit(&self, player: Uuid) -> bool {
        self.read(|l| l.ops.get(&player).is_some_and(|o| o.bypasses_player_limit))
    }

    /// Makes a player an operator. A `bypassesPlayerLimit` they have is kept.
    pub fn op(&self, player: Uuid, name: &str, level: u8) {
        self.change(|l| {
            let mut entry = Operator::new(player, name, level);
            entry.bypasses_player_limit =
                l.ops.get(&player).is_some_and(|o| o.bypasses_player_limit);
            l.ops.insert(player, entry);
        });
    }

    /// Takes the operator status of a player with this name; the player's ID.
    pub fn deop(&self, name: &str) -> Option<Uuid> {
        self.change(|l| {
            let id = *l
                .ops
                .iter()
                .find(|(_, o)| o.name.eq_ignore_ascii_case(name))?
                .0;
            l.ops.remove(&id).map(|_| id)
        })
    }

    /// Bans a player.
    pub fn ban(&self, player: Uuid, name: &str, by: BanBy<'_>) {
        let now = self.clock.wall();
        self.change(|l| {
            l.banned.insert(player, Ban::new(player, name, by, now));
        });
    }

    /// Lifts the ban of the player with this name; false if there was none.
    pub fn pardon(&self, name: &str) -> bool {
        self.change(|l| {
            let before = l.banned.len();
            l.banned.retain(|_, b| !b.name.eq_ignore_ascii_case(name));
            l.banned.len() != before
        })
    }

    /// Bans an address.
    pub fn ban_address(&self, address: IpAddr, by: BanBy<'_>) {
        let now = self.clock.wall();
        self.change(|l| {
            l.banned_ips.insert(address, IpBan::new(address, by, now));
        });
    }

    /// Lifts the ban of an address; false if there was none.
    pub fn pardon_address(&self, address: IpAddr) -> bool {
        self.change(|l| l.banned_ips.remove(&address).is_some())
    }

    /// The names of the banned players and the banned addresses.
    #[must_use]
    pub fn bans(&self) -> (Vec<String>, Vec<String>) {
        let now = self.clock.wall();
        self.read(|l| {
            let players = l.banned.values().filter(|b| b.entry.active(now));
            let ips = l.banned_ips.values().filter(|b| b.entry.active(now));
            (
                players.map(|b| b.name.clone()).collect(),
                ips.map(|b| b.ip.clone()).collect(),
            )
        })
    }

    /// Puts a player on the whitelist; false if already there.
    pub fn whitelist_add(&self, player: Uuid, name: &str) -> bool {
        self.change(|l| {
            let entry = Player {
                uuid: player,
                name: name.to_owned(),
            };
            l.whitelist.insert(player, entry).is_none()
        })
    }

    /// Takes the player with this name off the whitelist; false if not there.
    pub fn whitelist_remove(&self, name: &str) -> bool {
        self.change(|l| {
            let before = l.whitelist.len();
            l.whitelist
                .retain(|_, p| !p.name.eq_ignore_ascii_case(name));
            l.whitelist.len() != before
        })
    }

    /// The names on the whitelist.
    #[must_use]
    pub fn whitelisted(&self) -> Vec<String> {
        self.read(|l| l.whitelist.values().map(|p| p.name.clone()).collect())
    }

    /// Turns the whitelist on or off, until the instance stops.
    pub fn set_whitelist(&self, on: bool) {
        self.live.set(Setting::UseAllowlist(on));
    }

    /// The settings that can change while the instance runs.
    #[must_use]
    pub fn live(&self) -> &LiveSettings {
        &self.live
    }

    /// Reads `whitelist.json` again.
    ///
    /// # Errors
    ///
    /// The file cannot be read or is not in the vanilla format.
    pub fn reload_whitelist(&self) -> Result<(), AccessError> {
        let Some(files) = &self.files else {
            return Ok(());
        };
        let whitelist = files.read()?.whitelist;
        self.lists
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .whitelist = whitelist;
        self.live.recheck_players();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
