//! The settings that can change while the instance runs, in one place
//! ([ADR-0317](../../../../docs/adr/ADR-0317-change-settings-and-rules-while-running.md)).
//! The config file fills them at the start; commands and the management
//! protocol change them, through the kernel. A change lasts until the instance
//! stops.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{PoisonError, RwLock};

use crate::model::live_world::WorldLive;
use crate::model::{Setting, SettingName};

/// The values of [`Setting`]. Read by the edge and the kernel on each use.
#[derive(Debug)]
pub struct LiveSettings {
    motd: RwLock<String>,
    max_players: AtomicU32,
    use_allowlist: AtomicBool,
    accept_transfers: AtomicBool,
    view_distance: AtomicU32,
    enforce_allowlist: AtomicBool,
    status_replies: AtomicBool,
    hide_online_players: AtomicBool,
    player_idle_timeout: AtomicU32,
    operator_level: AtomicU32,
    /// Set when a player may have to leave; the kernel takes it each tick.
    recheck_players: AtomicBool,
    /// The settings of the worlds.
    pub(crate) world: WorldLive,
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
            enforce_allowlist: AtomicBool::new(false),
            status_replies: AtomicBool::new(true),
            hide_online_players: AtomicBool::new(false),
            player_idle_timeout: AtomicU32::new(0),
            operator_level: AtomicU32::new(4),
            recheck_players: AtomicBool::new(false),
            world: WorldLive::default(),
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
        const ORDER: Ordering = Ordering::Relaxed;
        if matches!(
            setting,
            Setting::UseAllowlist(true) | Setting::EnforceAllowlist(true)
        ) {
            self.recheck_players();
        }
        match setting {
            Setting::Motd(v) => *self.motd.write().unwrap_or_else(PoisonError::into_inner) = v,
            Setting::MaxPlayers(v) => self.max_players.store(v, ORDER),
            Setting::UseAllowlist(v) => self.use_allowlist.store(v, ORDER),
            Setting::AcceptTransfers(v) => self.accept_transfers.store(v, ORDER),
            Setting::ViewDistance(v) => self.view_distance.store(v, ORDER),
            Setting::EnforceAllowlist(v) => self.enforce_allowlist.store(v, ORDER),
            Setting::StatusReplies(v) => self.status_replies.store(v, ORDER),
            Setting::HideOnlinePlayers(v) => self.hide_online_players.store(v, ORDER),
            Setting::PlayerIdleTimeout(v) => self.player_idle_timeout.store(v, ORDER),
            Setting::OperatorUserPermissionLevel(v) => self.operator_level.store(v, ORDER),
            other => self.world.set(&other),
        }
    }

    /// One setting with its value now.
    #[must_use]
    pub fn get(&self, name: SettingName) -> Setting {
        use SettingName as N;
        if let Some(setting) = self.world.get(name) {
            return setting;
        }
        match name {
            N::Motd => Setting::Motd(self.motd()),
            N::MaxPlayers => Setting::MaxPlayers(self.max_players()),
            N::UseAllowlist => Setting::UseAllowlist(self.use_allowlist()),
            N::AcceptTransfers => Setting::AcceptTransfers(self.accept_transfers()),
            N::ViewDistance => Setting::ViewDistance(self.view_distance()),
            N::EnforceAllowlist => Setting::EnforceAllowlist(self.enforce_allowlist()),
            N::StatusReplies => Setting::StatusReplies(self.status_replies()),
            N::HideOnlinePlayers => Setting::HideOnlinePlayers(self.hide_online_players()),
            N::PlayerIdleTimeout => Setting::PlayerIdleTimeout(self.player_idle_timeout()),
            N::OperatorUserPermissionLevel => {
                Setting::OperatorUserPermissionLevel(self.operator_level().into())
            }
            // Answered by `world` above.
            _ => Setting::Autosave(self.world.autosave()),
        }
    }

    /// The same values, apart from this one: a change to either stays there.
    #[must_use]
    pub fn detached(&self) -> Self {
        Self::new(SettingName::ALL.iter().map(|n| self.get(*n)))
    }

    /// Asks the kernel to look again at who may stay.
    pub fn recheck_players(&self) {
        self.recheck_players.store(true, Ordering::Relaxed);
    }

    /// Whether [`Self::recheck_players`] was called since the last call of this.
    pub fn take_recheck(&self) -> bool {
        self.recheck_players.swap(false, Ordering::Relaxed)
    }

    /// Whether a player taken off the whitelist is kicked.
    #[must_use]
    pub fn enforce_allowlist(&self) -> bool {
        self.enforce_allowlist.load(Ordering::Relaxed)
    }

    /// Whether server list pings are answered.
    #[must_use]
    pub fn status_replies(&self) -> bool {
        self.status_replies.load(Ordering::Relaxed)
    }

    /// Whether the server list names no players.
    #[must_use]
    pub fn hide_online_players(&self) -> bool {
        self.hide_online_players.load(Ordering::Relaxed)
    }

    /// Minutes without an action before a kick; 0 never.
    #[must_use]
    pub fn player_idle_timeout(&self) -> u32 {
        self.player_idle_timeout.load(Ordering::Relaxed)
    }

    /// The level that `op` gives, 0 to 4.
    #[must_use]
    pub fn operator_level(&self) -> u8 {
        let level = self.operator_level.load(Ordering::Relaxed);
        u8::try_from(level).unwrap_or(4)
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

    /// The simulation distance in chunks.
    #[must_use]
    pub fn simulation_distance(&self) -> u32 {
        self.world.simulation_distance()
    }

    /// The view distance in chunks.
    #[must_use]
    pub fn view_distance(&self) -> u32 {
        self.view_distance.load(Ordering::Relaxed)
    }
}
