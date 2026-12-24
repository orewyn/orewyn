//! The settings that can change while the instance runs, in one place
//! ([ADR i0406](../../../../docs/adr/i0406-change-settings-and-rules-while-running.md)).
//! The config file fills them at the start; commands and the management
//! protocol change them, through the kernel. A change lasts until the instance
//! stops.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{PoisonError, RwLock};

use serde::{Deserialize, Serialize};

/// One setting with its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Setting {
    /// The server list message.
    Motd(String),
    /// The most players at once.
    MaxPlayers(u32),
    /// Whether only the whitelist and operators may join.
    UseAllowlist(bool),
    /// Whether players that arrive by a transfer are accepted.
    AcceptTransfers(bool),
    /// The chunks around a player that the client sees.
    ViewDistance(u32),
}

impl Setting {
    /// Which setting this is.
    #[must_use]
    pub const fn name(&self) -> SettingName {
        match self {
            Self::Motd(_) => SettingName::Motd,
            Self::MaxPlayers(_) => SettingName::MaxPlayers,
            Self::UseAllowlist(_) => SettingName::UseAllowlist,
            Self::AcceptTransfers(_) => SettingName::AcceptTransfers,
            Self::ViewDistance(_) => SettingName::ViewDistance,
        }
    }
}

/// Which setting a caller asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SettingName {
    /// [`Setting::Motd`].
    Motd,
    /// [`Setting::MaxPlayers`].
    MaxPlayers,
    /// [`Setting::UseAllowlist`].
    UseAllowlist,
    /// [`Setting::AcceptTransfers`].
    AcceptTransfers,
    /// [`Setting::ViewDistance`].
    ViewDistance,
}

/// The values of [`Setting`]. Read by the edge and the kernel on each use.
#[derive(Debug)]
pub struct LiveSettings {
    motd: RwLock<String>,
    max_players: AtomicU32,
    use_allowlist: AtomicBool,
    accept_transfers: AtomicBool,
    view_distance: AtomicU32,
}

/// The defaults of the config keys, for lists that have no config behind them.
impl Default for LiveSettings {
    fn default() -> Self {
        Self {
            motd: RwLock::default(),
            max_players: AtomicU32::new(20),
            use_allowlist: AtomicBool::new(false),
            accept_transfers: AtomicBool::new(false),
            view_distance: AtomicU32::new(10),
        }
    }
}

impl LiveSettings {
    /// Settings that start with these values.
    #[must_use]
    pub fn new(values: impl IntoIterator<Item = Setting>) -> Self {
        let live = Self::default();
        values.into_iter().for_each(|v| live.set(v));
        live
    }

    /// Changes one setting.
    pub fn set(&self, setting: Setting) {
        match setting {
            Setting::Motd(v) => *self.motd.write().unwrap_or_else(PoisonError::into_inner) = v,
            Setting::MaxPlayers(v) => self.max_players.store(v, Ordering::Relaxed),
            Setting::UseAllowlist(v) => self.use_allowlist.store(v, Ordering::Relaxed),
            Setting::AcceptTransfers(v) => self.accept_transfers.store(v, Ordering::Relaxed),
            Setting::ViewDistance(v) => self.view_distance.store(v, Ordering::Relaxed),
        }
    }

    /// One setting with its value now.
    #[must_use]
    pub fn get(&self, name: SettingName) -> Setting {
        match name {
            SettingName::Motd => Setting::Motd(self.motd()),
            SettingName::MaxPlayers => Setting::MaxPlayers(self.max_players()),
            SettingName::UseAllowlist => Setting::UseAllowlist(self.use_allowlist()),
            SettingName::AcceptTransfers => Setting::AcceptTransfers(self.accept_transfers()),
            SettingName::ViewDistance => Setting::ViewDistance(self.view_distance()),
        }
    }

    /// The same values, apart from this one: a change to either stays there.
    #[must_use]
    pub fn detached(&self) -> Self {
        use SettingName as N;
        let names = [
            N::Motd,
            N::MaxPlayers,
            N::UseAllowlist,
            N::AcceptTransfers,
            N::ViewDistance,
        ];
        Self::new(names.map(|n| self.get(n)))
    }

    /// The server list message.
    #[must_use]
    pub fn motd(&self) -> String {
        let motd = self.motd.read().unwrap_or_else(PoisonError::into_inner);
        motd.clone()
    }

    /// The most players at once.
    #[must_use]
    pub fn max_players(&self) -> u32 {
        self.max_players.load(Ordering::Relaxed)
    }

    /// Whether the whitelist is on.
    #[must_use]
    pub fn use_allowlist(&self) -> bool {
        self.use_allowlist.load(Ordering::Relaxed)
    }

    /// Whether transfers are accepted.
    #[must_use]
    pub fn accept_transfers(&self) -> bool {
        self.accept_transfers.load(Ordering::Relaxed)
    }

    /// The view distance in chunks.
    #[must_use]
    pub fn view_distance(&self) -> u32 {
        self.view_distance.load(Ordering::Relaxed)
    }
}
