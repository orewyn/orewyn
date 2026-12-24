//! Who is an operator, who is banned and who is on the whitelist, in the
//! vanilla files `ops.json`, `banned-players.json`, `banned-ips.json` and
//! `whitelist.json` ([ADR 0205](../../../../docs/adr/0205-the-access-lists.md)).
//!
//! One store serves the login check of the edge and the commands of the
//! kernel. A change is written to its file at once.

mod files;
mod notices;
mod records;
mod time;

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{PoisonError, RwLock};

use uuid::Uuid;

pub use files::{AccessError, AccessFiles};
use files::{Ban, IpBan, Operator, Player};
pub use notices::{Change, Notices};
pub use time::{iso_time, parse_iso_time};

/// Who gave a ban.
#[derive(Debug, Clone, Copy)]
pub struct BanBy<'a> {
    /// The name of the operator, or `Server` for the console.
    pub source: &'a str,
    /// Why.
    pub reason: &'a str,
}

/// Why a player may not join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Banned, with the reason.
    Banned(String),
    /// The address is banned, with the reason.
    BannedAddress(String),
    /// The whitelist is on and the player is not on it.
    NotWhitelisted,
}

#[derive(Debug, Clone, Default)]
struct Lists {
    ops: BTreeMap<Uuid, Operator>,
    whitelist: BTreeMap<Uuid, Player>,
    banned: BTreeMap<Uuid, Ban>,
    banned_ips: BTreeMap<IpAddr, IpBan>,
    whitelist_on: bool,
}

/// The access lists of an instance.
#[derive(Debug, Default)]
pub struct Access {
    files: Option<AccessFiles>,
    lists: RwLock<Lists>,
    notices: Notices,
}

impl Access {
    /// Reads the four files. A missing file is an empty list.
    ///
    /// # Errors
    ///
    /// A file cannot be read or is not in the vanilla format.
    pub fn load(files: AccessFiles, whitelist_on: bool) -> Result<Self, AccessError> {
        let mut lists = files.read()?;
        lists.whitelist_on = whitelist_on;
        Ok(Self {
            files: Some(files),
            lists: RwLock::new(lists),
            notices: Notices::default(),
        })
    }

    /// Lists that live in memory only, for tests and replays.
    #[must_use]
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// The same lists with no files behind them: changes are not written.
    #[must_use]
    pub fn detached(&self) -> Self {
        Self {
            files: None,
            lists: RwLock::new(self.read(Clone::clone)),
            notices: Notices::default(),
        }
    }

    fn read<T>(&self, f: impl FnOnce(&Lists) -> T) -> T {
        f(&self.lists.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn change<T>(&self, f: impl FnOnce(&mut Lists) -> T) -> T {
        let mut lists = self.lists.write().unwrap_or_else(PoisonError::into_inner);
        // ponytail: a copy of all lists for each change. Upgrade path: each
        // method names what it changed, when lists are too large to copy.
        let before = self.notices.heard().then(|| lists.clone());
        let out = f(&mut lists);
        if let Some(before) = before {
            self.notices.send(notices::changes(&before, &lists));
        }
        if let Some(files) = &self.files
            && let Err(e) = files.write(&lists)
        {
            tracing::warn!("an access list was not saved: {e}");
        }
        out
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

    /// Makes a player an operator.
    pub fn op(&self, player: Uuid, name: &str, level: u8) {
        self.change(|l| {
            let entry = Operator::new(player, name, level);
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
        self.change(|l| {
            l.banned.insert(player, Ban::new(player, name, by));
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
        self.change(|l| {
            l.banned_ips.insert(address, IpBan::new(address, by));
        });
    }

    /// Lifts the ban of an address; false if there was none.
    pub fn pardon_address(&self, address: IpAddr) -> bool {
        self.change(|l| l.banned_ips.remove(&address).is_some())
    }

    /// The names of the banned players and the banned addresses.
    #[must_use]
    pub fn bans(&self) -> (Vec<String>, Vec<String>) {
        self.read(|l| {
            let players = l.banned.values().filter(|b| b.entry.active());
            let ips = l.banned_ips.values().filter(|b| b.entry.active());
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
        self.lists
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .whitelist_on = on;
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
        Ok(())
    }

    /// Why a player at an address may not join, if so. Operators pass the whitelist.
    #[must_use]
    pub fn refusal(&self, player: Uuid, address: IpAddr) -> Option<Refusal> {
        self.read(|l| {
            if let Some(b) = l.banned.get(&player).filter(|b| b.entry.active()) {
                return Some(Refusal::Banned(b.entry.reason.clone()));
            }
            if let Some(b) = l.banned_ips.get(&address).filter(|b| b.entry.active()) {
                return Some(Refusal::BannedAddress(b.entry.reason.clone()));
            }
            let listed = l.whitelist.contains_key(&player) || l.ops.contains_key(&player);
            (l.whitelist_on && !listed).then_some(Refusal::NotWhitelisted)
        })
    }
}

#[cfg(test)]
mod tests;
