//! What plugins say single viewers see of players, NPCs and plugin entities. Viewers and
//! players are kept by UUID, so that a reconnect changes nothing.

use std::collections::BTreeMap;
use std::sync::Arc;

use uuid::Uuid;

use super::scene::Player;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{EntityKey, HiddenChange, HiddenSubject, Look, Sight};

/// The most players, NPCs and entities that one plugin has rules about, of each kind.
pub(super) const MAX_SUBJECTS: usize = 4096;

/// Whom a rule is about, by what stays the same across reconnects and respawns.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Subject {
    Player(Uuid),
    Npc { world: String, number: u32 },
    Entity { world: String, number: u32 },
}

/// What one plugin says about one subject: what every viewer sees, and who differs.
#[derive(Debug, Clone, Default)]
struct Rule<V> {
    everyone: V,
    viewers: BTreeMap<Uuid, V>,
}

impl<V: Clone> Rule<V> {
    fn value(&self, viewer: Uuid) -> V {
        self.viewers.get(&viewer).unwrap_or(&self.everyone).clone()
    }
}

/// The rules of each plugin. The default value says nothing; of what several plugins say,
/// the greatest counts.
#[derive(Debug, Clone, Default)]
pub(crate) struct Rules<V>(BTreeMap<String, BTreeMap<Subject, Rule<V>>>);

impl<V: Clone + Ord + Default> Rules<V> {
    /// What holds for `viewer` of `subject`, by the rules as they stand.
    pub(super) fn value(&self, viewer: Uuid, subject: &Subject) -> V {
        let rules = self.0.values().filter_map(|s| s.get(subject));
        rules.map(|r| r.value(viewer)).max().unwrap_or_default()
    }

    /// Whether a plugin said `value` of `subject` for everyone, whatever single viewers get.
    pub(super) fn for_everyone(&self, subject: &Subject, value: &V) -> bool {
        let mut rules = self.0.values().filter_map(|s| s.get(subject));
        rules.any(|r| r.everyone == *value)
    }

    /// Sets what holds for `viewer`, or everyone; `false` when the plugin has no room for
    /// another subject.
    pub(super) fn set(
        &mut self,
        plugin: &str,
        viewer: Option<Uuid>,
        subject: &Subject,
        value: V,
    ) -> bool {
        let subjects = self.0.entry(plugin.to_owned()).or_default();
        if !subjects.contains_key(subject) && subjects.len() >= MAX_SUBJECTS {
            return false;
        }
        let rule = subjects.entry(subject.clone()).or_default();
        match viewer {
            None => {
                rule.everyone = value;
                rule.viewers.clear();
            }
            Some(viewer) if value == rule.everyone => {
                rule.viewers.remove(&viewer);
            }
            Some(viewer) => {
                rule.viewers.insert(viewer, value);
            }
        }
        if rule.everyone == V::default() && rule.viewers.is_empty() {
            subjects.remove(subject);
        }
        true
    }

    pub(super) fn unload(&mut self, gone: &str) {
        for subjects in self.0.values_mut() {
            subjects.retain(|s, _| match s {
                Subject::Player(_) => true,
                Subject::Npc { world, .. } | Subject::Entity { world, .. } => world != gone,
            });
        }
    }

    pub(super) fn drop_plugin(&mut self, plugin: &str) {
        self.0.remove(plugin);
    }

    /// Forgets what every plugin said about `subject`.
    pub(super) fn forget(&mut self, subject: &Subject) {
        for subjects in self.0.values_mut() {
            subjects.remove(subject);
        }
    }
}

impl Rules<Sight> {
    /// Whether `/list` names `player` to `viewer`: all but those unlisted for it. The
    /// console, `None`, and a player itself are told of everyone.
    pub(crate) fn lists(&self, viewer: Option<Uuid>, player: Uuid) -> bool {
        viewer.is_none_or(|v| {
            v == player || self.value(v, &Subject::Player(player)) != Sight::Unlisted
        })
    }
}

/// What holds between a viewer and an entity; pairs that no rule speaks of are not in it.
pub(super) type Resolved<V> = BTreeMap<(EntityId, EntityId), V>;

impl State {
    /// Applies what a plugin asked, unless it was turned off in the meantime.
    pub(crate) fn apply_hidden(&mut self, plugin: &str, change: HiddenChange) {
        if !self.plugin_runs(plugin) {
            return;
        }
        let uuid = |entity: EntityId| {
            let mut players = self.players.iter();
            players.find(|(_, e)| **e == entity).map(|(uuid, _)| *uuid)
        };
        // A player who left in this tick has no UUID here any more.
        let viewer = match change.viewer.map(uuid) {
            Some(None) => return,
            viewer => viewer.flatten(),
        };
        let subject = match change.subject {
            HiddenSubject::Player(entity) => match uuid(entity) {
                Some(uuid) => Subject::Player(uuid),
                None => return,
            },
            HiddenSubject::Npc { world, number } => Subject::Npc { world, number },
            HiddenSubject::Entity { world, number } => Subject::Entity { world, number },
        };
        let room = match change.look {
            Look::Sight(sight) => {
                self.tracking.tab.changed();
                let rules = Arc::make_mut(&mut self.tracking.hidden.rules);
                rules.set(plugin, viewer, &subject, sight)
            }
            Look::Outline(color) => self.tracking.outlines.set(plugin, viewer, &subject, color),
            Look::Gear(items) => self.tracking.gear.set(plugin, viewer, &subject, items),
        };
        if !room {
            tracing::warn!(
                plugin.id = plugin,
                minecraft.operation.limit = MAX_SUBJECTS,
                "too many hidden, outlined or dressed"
            );
        }
    }

    /// The rules as they hold now between the players and the entities that are here.
    pub(super) fn resolve_rules<V: Clone + Ord + Default>(
        &self,
        rules: &Rules<V>,
        players: &[Player],
    ) -> Resolved<V> {
        let mut resolved = Resolved::new();
        for (plugin, subjects) in &rules.0 {
            for (subject, rule) in subjects {
                let Some(entity) = self.entity_of(plugin, subject) else {
                    continue;
                };
                for viewer in players.iter().filter(|p| p.entity != entity) {
                    let value = rule.value(viewer.uuid);
                    if value != V::default() {
                        let best = resolved.entry((viewer.entity, entity)).or_default();
                        *best = value.max(std::mem::take(best));
                    }
                }
            }
        }
        resolved
    }

    /// The entity that a subject of `plugin` is now.
    fn entity_of(&self, plugin: &str, subject: &Subject) -> Option<EntityId> {
        match subject {
            Subject::Player(uuid) => self.players.get(uuid).copied(),
            Subject::Npc { world, number } => {
                let uuid = self.npcs.uuid(world, plugin, *number)?;
                // An NPC spawned in this tick has no entity yet; NPCs get theirs before
                // the trackers run.
                self.tracking.npcs.id(uuid)
            }
            Subject::Entity { world, number } => {
                let key = EntityKey {
                    plugin: plugin.to_owned(),
                    world: world.clone(),
                    number: *number,
                };
                self.entities.owned.get(&key).copied()
            }
        }
    }
}

#[cfg(test)]
mod tests;
