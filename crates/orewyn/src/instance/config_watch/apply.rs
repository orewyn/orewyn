//! One changed text of the file: its live keys are applied, and the rest are named.

use std::collections::BTreeSet;

use crate::config::{Config, PluginSettings, changed_keys};
use crate::instance::{logging, settings};
use crate::model::{Difficulty, EdgeLink, ManagementCall, SettingName};

use super::ConfigWatch;

/// The key that fills `setting`. Autosave has none.
fn key(setting: SettingName) -> Option<&'static str> {
    use SettingName as N;
    Some(match setting {
        N::Motd => "motd",
        N::MaxPlayers => "max-players",
        N::UseAllowlist => "white-list",
        N::AcceptTransfers => "allow-transfers",
        N::ViewDistance => "worlds.view-distance",
        N::EnforceAllowlist => "enforce-whitelist",
        N::StatusReplies => "enable-status",
        N::HideOnlinePlayers => "hide-online-players",
        N::PlayerIdleTimeout => "player-idle-timeout",
        N::OperatorUserPermissionLevel => "op-permission-level",
        N::PauseWhenEmptySeconds => "pause-when-empty-seconds",
        N::SpawnProtectionRadius => "spawn-protection",
        N::AllowFlight => "allow-flight",
        N::GameMode => "gamemode",
        N::ForceGameMode => "force-gamemode",
        N::EntityBroadcastRange => "entity-broadcast-range-percentage",
        N::SimulationDistance => "regions.simulation-distance-chunks",
        N::Autosave => return None,
    })
}

/// The settings that a proxy holds for its game instances
/// ([ADR-0317](../../../../../docs/adr/ADR-0317-change-settings-and-rules-while-running.md)).
fn of_the_proxy(setting: SettingName) -> bool {
    use SettingName as N;
    matches!(
        setting,
        N::Motd
            | N::AcceptTransfers
            | N::ViewDistance
            | N::StatusReplies
            | N::HideOnlinePlayers
            | N::PlayerIdleTimeout
    )
}

/// Whether the reload of the plugins takes the key over. The switches of the parts of vanilla
/// survival, `vanilla:...`, are read at start.
fn of_the_reload(key: &str) -> bool {
    let at_start = ["plugins.dir", "plugins.cache-dir", "plugins.threads"];
    let plugin = key.starts_with("plugins.")
        && !at_start.contains(&key)
        && !key.starts_with("plugins.\"vanilla:");
    plugin || key.starts_with("events.")
}

/// What a plugin table holds that the reload does not take over.
fn plugin_keys_at_start(old: &Config, new: &Config) -> Vec<String> {
    let (old, new) = (&old.plugins, &new.plugins);
    let ids: BTreeSet<&String> = (old.hosts.keys().chain(new.hosts.keys()))
        .chain(old.namespaces.keys().chain(new.namespaces.keys()))
        .collect();
    let hosts = |c: &PluginSettings, id: &str| c.hosts.get(id).cloned().unwrap_or_default();
    let mut keys = Vec::new();
    for id in ids {
        if hosts(old, id) != hosts(new, id) {
            keys.push(format!("plugins.\"{id}\".permissions.hosts"));
        }
        if old.namespaces.get(id) != new.namespaces.get(id) {
            keys.push(format!("plugins.\"{id}\".database"));
        }
    }
    keys
}

fn applied(key: &str) {
    tracing::info!(
        minecraft.config.key = %key,
        "a changed key of the config file was applied"
    );
}

fn needs_restart(key: &str) {
    tracing::warn!(
        minecraft.config.key = %key,
        "a changed key of the config file needs a restart"
    );
}

/// Asks the kernel, which records the change for a replay.
async fn change(link: &EdgeLink, key: &str, call: ManagementCall) {
    if link.manage(call).await.is_ok() {
        applied(key);
    } else {
        tracing::error!(
            minecraft.config.key = %key,
            "a changed key of the config file was not taken; change it again"
        );
    }
}

impl ConfigWatch {
    /// Applies what `text` changes. A file that is refused changes nothing.
    pub(super) async fn apply(&mut self, link: &EdgeLink, text: String) {
        let read = Config::from_toml_over(&text, self.properties.as_ref())
            .and_then(|config| Ok((config, changed_keys(&self.text, &text)?)));
        let (config, changed) = match read {
            Ok(read) => read,
            Err(e) => {
                tracing::error!(
                    target: "orewyn::alert",
                    { exception.message = %e },
                    "the changed config file is not applied"
                );
                return;
            }
        };
        let mut taken = self.settings(link, &config).await;
        taken.extend(self.difficulties(link, &config).await);
        taken.extend(self.levels(&config));
        for key in changed {
            if !taken.contains(&key) && !of_the_reload(&key) {
                needs_restart(&key);
            }
        }
        for key in plugin_keys_at_start(&self.config, &config) {
            needs_restart(&key);
        }
        (self.text, self.config) = (text, config);
    }

    /// Applies the settings that changed. Returns the keys that it answered for.
    async fn settings(&self, link: &EdgeLink, new: &Config) -> BTreeSet<String> {
        let (was, now) = (settings::live(&self.config), settings::live(new));
        let mut taken = BTreeSet::new();
        for &name in SettingName::ALL {
            let Some(key) = key(name) else { continue };
            if self.game && of_the_proxy(name) {
                continue;
            }
            // Typed, so also a value that only `server.properties` gave before.
            let setting = now.get(name);
            if was.get(name) != setting {
                change(link, key, ManagementCall::SetSetting(setting)).await;
            }
            taken.insert(key.to_owned());
        }
        taken
    }

    /// Applies the difficulty of each world that names another one. A key that is gone
    /// leaves the difficulty that the world saved, and is named as needing a restart.
    async fn difficulties(&self, link: &EdgeLink, new: &Config) -> BTreeSet<String> {
        let mut taken = BTreeSet::new();
        for world in &new.worlds.worlds {
            let was = self.config.worlds.worlds.iter().find(|w| w.id == world.id);
            let Some((was, name)) = was.zip(world.difficulty.as_deref()) else {
                continue;
            };
            let key = format!("worlds.\"{}\".difficulty", world.id);
            if was.difficulty.as_deref() != Some(name)
                && let Some(difficulty) = Difficulty::parse(name)
            {
                let call = ManagementCall::WorldDifficulty(world.id.clone(), difficulty);
                change(link, &key, call).await;
            }
            taken.insert(key);
        }
        taken
    }

    /// Gives the log the levels of `new`. Returns the keys that it answered for.
    fn levels(&self, new: &Config) -> BTreeSet<String> {
        let (was, now) = (&self.config.plugins.log_levels, &new.plugins.log_levels);
        let level_changed = self.config.log.level != new.log.level;
        let ids: BTreeSet<&String> = was.keys().chain(now.keys()).collect();
        let plugins: Vec<String> = ids
            .into_iter()
            .filter(|id| was.get(*id) != now.get(*id))
            .map(|id| format!("plugins.\"{id}\".log-level"))
            .collect();
        if !level_changed && plugins.is_empty() {
            return BTreeSet::new();
        }
        // Not the log of this process: whoever started it owns its levels.
        let Some(level_holds) = logging::change(new.log.level, now) else {
            for key in &plugins {
                needs_restart(key);
            }
            return BTreeSet::new();
        };
        for key in &plugins {
            applied(key);
        }
        match (level_changed, level_holds) {
            (true, true) => applied("log.level"),
            (true, false) => tracing::warn!(
                minecraft.config.key = "log.level",
                "a changed key of the config file has no effect, because RUST_LOG wins over it"
            ),
            (false, _) => {}
        }
        BTreeSet::from(["log.level".to_owned()])
    }
}
