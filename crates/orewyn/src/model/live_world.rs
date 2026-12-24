//! The live settings of the worlds, a part of [`LiveSettings`](crate::model::LiveSettings).

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use crate::model::{GameMode, Setting, SettingName};

const ORDER: Ordering = Ordering::Relaxed;

/// The values of the settings of the worlds.
#[derive(Debug)]
pub(crate) struct WorldLive {
    pause_when_empty_seconds: AtomicU32,
    spawn_protection_radius: AtomicU32,
    allow_flight: AtomicBool,
    game_mode: AtomicU8,
    force_game_mode: AtomicBool,
    entity_broadcast_range: AtomicU32,
    simulation_distance: AtomicU32,
    autosave: AtomicBool,
}

const MODES: [GameMode; 4] = [
    GameMode::Survival,
    GameMode::Creative,
    GameMode::Adventure,
    GameMode::Spectator,
];

fn number(mode: GameMode) -> u8 {
    (0..).zip(MODES).find(|m| m.1 == mode).map_or(0, |m| m.0)
}

/// The defaults of the config keys.
impl Default for WorldLive {
    fn default() -> Self {
        Self {
            pause_when_empty_seconds: AtomicU32::new(60),
            spawn_protection_radius: AtomicU32::new(16),
            allow_flight: AtomicBool::new(false),
            game_mode: AtomicU8::new(number(GameMode::Survival)),
            force_game_mode: AtomicBool::new(false),
            entity_broadcast_range: AtomicU32::new(100),
            simulation_distance: AtomicU32::new(10),
            autosave: AtomicBool::new(true),
        }
    }
}

impl WorldLive {
    /// Changes the setting, if it is one of the worlds.
    pub(crate) fn set(&self, setting: &Setting) {
        match *setting {
            Setting::PauseWhenEmptySeconds(v) => self.pause_when_empty_seconds.store(v, ORDER),
            Setting::SpawnProtectionRadius(v) => self.spawn_protection_radius.store(v, ORDER),
            Setting::AllowFlight(v) => self.allow_flight.store(v, ORDER),
            Setting::GameMode(v) => self.game_mode.store(number(v), ORDER),
            Setting::ForceGameMode(v) => self.force_game_mode.store(v, ORDER),
            Setting::EntityBroadcastRange(v) => self.entity_broadcast_range.store(v, ORDER),
            Setting::SimulationDistance(v) => self.simulation_distance.store(v, ORDER),
            Setting::Autosave(v) => self.autosave.store(v, ORDER),
            _ => {}
        }
    }

    /// The setting of the worlds with this name; `None` for another one.
    pub(crate) fn get(&self, name: SettingName) -> Option<Setting> {
        use SettingName as N;
        Some(match name {
            N::PauseWhenEmptySeconds => {
                Setting::PauseWhenEmptySeconds(self.pause_when_empty_seconds())
            }
            N::SpawnProtectionRadius => {
                Setting::SpawnProtectionRadius(self.spawn_protection_radius())
            }
            N::AllowFlight => Setting::AllowFlight(self.allow_flight()),
            N::GameMode => Setting::GameMode(self.game_mode()),
            N::ForceGameMode => Setting::ForceGameMode(self.force_game_mode()),
            N::EntityBroadcastRange => Setting::EntityBroadcastRange(self.entity_broadcast_range()),
            N::SimulationDistance => Setting::SimulationDistance(self.simulation_distance()),
            N::Autosave => Setting::Autosave(self.autosave()),
            _ => return None,
        })
    }

    pub(crate) fn pause_when_empty_seconds(&self) -> u32 {
        self.pause_when_empty_seconds.load(ORDER)
    }

    pub(crate) fn spawn_protection_radius(&self) -> u32 {
        self.spawn_protection_radius.load(ORDER)
    }

    pub(crate) fn allow_flight(&self) -> bool {
        self.allow_flight.load(ORDER)
    }

    pub(crate) fn game_mode(&self) -> GameMode {
        let mode = MODES.get(usize::from(self.game_mode.load(ORDER)));
        mode.copied().unwrap_or(GameMode::Survival)
    }

    pub(crate) fn force_game_mode(&self) -> bool {
        self.force_game_mode.load(ORDER)
    }

    pub(crate) fn entity_broadcast_range(&self) -> u32 {
        self.entity_broadcast_range.load(ORDER)
    }

    pub(crate) fn simulation_distance(&self) -> u32 {
        self.simulation_distance.load(ORDER)
    }

    pub(crate) fn autosave(&self) -> bool {
        self.autosave.load(ORDER)
    }
}
