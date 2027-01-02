//! The plugins of the instance, as the management protocol lists them. The host says which
//! are on at the start and after each reload, the kernel which are paused; a change of
//! either is told to the listeners
//! ([ADR-3740](../../../../../docs/adr/ADR-3740-orewyns-own-management-methods.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::PoisonError;

use super::Access;
use crate::model::management::{Notice, PluginState, PluginStatus};

/// What the host and the kernel have said.
#[derive(Debug, Default)]
pub(super) struct Board {
    /// Each plugin as on or off, by ID.
    plugins: BTreeMap<String, PluginStatus>,
    /// The paused ones, with why.
    paused: BTreeMap<String, String>,
    /// Those that did not load at the start. A reload does not try them again until their
    /// package leaves or joins the instance.
    failed: BTreeSet<String>,
}

impl Board {
    fn view(&self, plugin: &PluginStatus) -> PluginStatus {
        let mut seen = plugin.clone();
        if let Some(why) = self.paused.get(&seen.id)
            && seen.state == PluginState::On
        {
            (seen.state, seen.reason) = (PluginState::Paused, Some(why.clone()));
        }
        seen
    }

    fn list(&self) -> Vec<PluginStatus> {
        self.plugins.values().map(|p| self.view(p)).collect()
    }

    /// What is not as in `before`, and what `also` names.
    fn changed(&self, before: &[PluginStatus], also: &[String]) -> Vec<PluginStatus> {
        let mut now = self.list();
        now.retain(|p| also.contains(&p.id) || !before.contains(p));
        now
    }
}

impl Access {
    fn board<T>(&self, f: impl FnOnce(&mut Board) -> T) -> T {
        f(&mut self.plugins.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Every plugin, by ID.
    #[must_use]
    pub fn plugins(&self) -> Vec<PluginStatus> {
        self.board(|b| b.list())
    }

    /// The plugins of the start. `failed` are those that did not load. Nothing is told:
    /// nothing has changed yet.
    pub fn start_plugins(&self, plugins: Vec<PluginStatus>, failed: BTreeSet<String>) {
        self.board(|b| {
            b.plugins = plugins.into_iter().map(|p| (p.id.clone(), p)).collect();
            b.failed = failed;
        });
    }

    /// The plugins after a reload. `reloaded` are those that the reload touched, and
    /// `moved` those among them that it added or removed.
    pub fn reload_plugins(
        &self,
        plugins: Vec<PluginStatus>,
        reloaded: &[String],
        moved: &[String],
    ) {
        let changed = self.board(|b| {
            let before = b.list();
            for id in reloaded {
                // New code starts with no pause.
                b.paused.remove(id);
            }
            for id in moved {
                b.failed.remove(id);
            }
            let old = std::mem::take(&mut b.plugins);
            for mut plugin in plugins {
                if plugin.state == PluginState::On
                    && b.failed.contains(&plugin.id)
                    && let Some(was) = old.get(&plugin.id)
                {
                    (plugin.state, plugin.reason) = (was.state, was.reason.clone());
                }
                b.plugins.insert(plugin.id.clone(), plugin);
            }
            b.changed(&before, reloaded)
        });
        if !changed.is_empty() {
            self.notices.send(vec![Notice::Plugins {
                plugins: changed,
                refused: None,
            }]);
        }
    }

    /// Tells the listeners that a reload was refused, and why. Nothing changed.
    pub fn refuse_plugin_reload(&self, why: String) {
        self.notices.send(vec![Notice::Plugins {
            plugins: Vec::new(),
            refused: Some(why),
        }]);
    }

    /// The plugins that are paused now, with why.
    pub fn pause_plugins(&self, paused: BTreeMap<String, String>) {
        let changed = self.board(|b| {
            if b.paused == paused {
                return Vec::new();
            }
            let before = b.list();
            b.paused = paused;
            b.changed(&before, &[])
        });
        if !changed.is_empty() {
            self.notices.send(vec![Notice::Plugins {
                plugins: changed,
                refused: None,
            }]);
        }
    }
}
