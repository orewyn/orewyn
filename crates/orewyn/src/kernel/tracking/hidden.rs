//! What plugins hide from whom: players, NPCs and plugin entities that some viewers do not
//! see ([ADR i0516](../../../../docs/adr/i0516-plugins-hide-entities-from-viewers.md)).
//! Viewers and players are kept by UUID, so that a reconnect reveals nothing.

use std::collections::BTreeMap;

use uuid::Uuid;

use super::scene::Player;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{EntityKey, HiddenChange, HiddenSubject, NpcKey, Sight};

/// The most players, NPCs and entities that one plugin hides at once.
const MAX_SUBJECTS: usize = 4096;

/// What is hidden, by what stays the same across reconnects and respawns.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Subject {
    Player(Uuid),
    Npc { world: String, number: u32 },
    Entity { world: String, number: u32 },
}

/// What one plugin says about one subject: what every viewer sees, and who differs.
#[derive(Debug)]
struct Rule {
    everyone: Sight,
    viewers: BTreeMap<Uuid, Sight>,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            everyone: Sight::Shown,
            viewers: BTreeMap::new(),
        }
    }
}

/// The rules of each plugin. A viewer sees the least that any of them allows.
#[derive(Debug, Default)]
struct Rules(BTreeMap<String, BTreeMap<Subject, Rule>>);

impl Rules {
    /// Sets what `viewer`, or everyone, sees of `subject`; `false` when the plugin has no
    /// room for another subject.
    fn set(&mut self, plugin: &str, viewer: Option<Uuid>, subject: &Subject, sight: Sight) -> bool {
        let subjects = self.0.entry(plugin.to_owned()).or_default();
        if !subjects.contains_key(subject) && subjects.len() >= MAX_SUBJECTS {
            return false;
        }
        let rule = subjects.entry(subject.clone()).or_default();
        match viewer {
            None => {
                rule.everyone = sight;
                rule.viewers.clear();
            }
            Some(viewer) if sight == rule.everyone => {
                rule.viewers.remove(&viewer);
            }
            Some(viewer) => {
                rule.viewers.insert(viewer, sight);
            }
        }
        if rule.everyone == Sight::Shown && rule.viewers.is_empty() {
            subjects.remove(subject);
        }
        true
    }
}

/// Who does not see what, as the last tracking pass resolved the rules.
pub(super) type Unseen = BTreeMap<(EntityId, EntityId), Sight>;

/// What the kernel keeps about hidden entities.
#[derive(Debug, Default)]
pub(super) struct Hidden {
    rules: Rules,
    pub(super) unseen: Unseen,
}

impl Hidden {
    /// Whether `viewer` does not see `entity`.
    pub(super) fn hides(&self, viewer: EntityId, entity: EntityId) -> bool {
        self.unseen.contains_key(&(viewer, entity))
    }

    /// Whether `viewer` does not even see `player` in the tab list.
    pub(super) fn unlists(&self, viewer: EntityId, player: EntityId) -> bool {
        self.unseen.get(&(viewer, player)) == Some(&Sight::Unlisted)
    }

    pub(super) fn unload(&mut self, gone: &str) {
        for subjects in self.rules.0.values_mut() {
            subjects.retain(|s, _| match s {
                Subject::Player(_) => true,
                Subject::Npc { world, .. } | Subject::Entity { world, .. } => world != gone,
            });
        }
    }

    pub(super) fn drop_plugin(&mut self, plugin: &str) {
        self.rules.0.remove(plugin);
    }
}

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
        let hidden = &mut self.tracking.hidden;
        if !hidden.rules.set(plugin, viewer, &subject, change.sight) {
            tracing::warn!(plugin, limit = MAX_SUBJECTS, "too many hidden entities");
        }
        self.tracking.tab.changed();
    }

    /// Resolves the rules to the entities that are here now, for this tick's pass.
    pub(super) fn resolve_hidden(&mut self, players: &[Player]) {
        let mut unseen = Unseen::new();
        for (plugin, subjects) in &self.tracking.hidden.rules.0 {
            for (subject, rule) in subjects {
                let Some(entity) = self.entity_of(plugin, subject) else {
                    continue;
                };
                for viewer in players.iter().filter(|p| p.entity != entity) {
                    let sight = *rule.viewers.get(&viewer.uuid).unwrap_or(&rule.everyone);
                    if sight != Sight::Shown {
                        let worst = unseen.entry((viewer.entity, entity)).or_insert(sight);
                        *worst = sight.max(*worst);
                    }
                }
            }
        }
        self.tracking.hidden.unseen = unseen;
    }

    /// The entity that a subject of `plugin` is now.
    fn entity_of(&self, plugin: &str, subject: &Subject) -> Option<EntityId> {
        match subject {
            Subject::Player(uuid) => self.players.get(uuid).copied(),
            Subject::Npc { world, number } => {
                let uuid = self.npcs.uuid(world, plugin, *number)?;
                // An NPC spawned in this tick has no entity yet; NPCs get theirs before
                // the trackers run.
                self.tracking.npc_id(uuid)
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

    /// Whether `listener` sees the player or NPC that a sound follows.
    pub(crate) fn sees_entity(&self, listener: EntityId, source: EntityId) -> bool {
        !self.tracking.hidden.hides(listener, source)
    }

    /// The UUID of the plugin's NPC with this number in the listener's world, when the
    /// listener sees it.
    pub(crate) fn seen_npc(&self, listener: EntityId, key: &NpcKey) -> Option<Uuid> {
        let uuid = self.npcs.uuid(&key.world, &key.plugin, key.number)?;
        let entity = self.tracking.npc_id(uuid);
        entity
            .is_none_or(|e| self.sees_entity(listener, e))
            .then_some(uuid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sight(rules: &Rules, viewer: Uuid, subject: &Subject) -> Option<Sight> {
        let of = rules.0.values().filter_map(|s| s.get(subject));
        of.map(|r| *r.viewers.get(&viewer).unwrap_or(&r.everyone))
            .max()
    }

    #[test]
    fn a_viewer_differs_from_everyone_until_everyone_is_set_again() {
        let (ann, bob) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let who = Subject::Player(Uuid::from_u128(3));
        let mut rules = Rules::default();
        rules.set("a", None, &who, Sight::Hidden);
        rules.set("a", Some(ann), &who, Sight::Shown);
        assert_eq!(sight(&rules, ann, &who), Some(Sight::Shown));
        assert_eq!(sight(&rules, bob, &who), Some(Sight::Hidden));
        rules.set("b", Some(ann), &who, Sight::Unlisted);
        assert_eq!(sight(&rules, ann, &who), Some(Sight::Unlisted));
        rules.set("b", Some(ann), &who, Sight::Shown);
        rules.set("a", None, &who, Sight::Shown);
        assert_eq!(sight(&rules, bob, &who), None);
    }

    #[test]
    fn a_plugin_hides_a_bounded_number() {
        let mut rules = Rules::default();
        let entity = |number| Subject::Entity {
            world: String::new(),
            number,
        };
        for n in 0..u32::try_from(MAX_SUBJECTS).unwrap_or(0) {
            assert!(rules.set("a", None, &entity(n), Sight::Hidden));
        }
        assert!(!rules.set("a", None, &entity(u32::MAX), Sight::Hidden));
        assert!(rules.set("a", None, &entity(0), Sight::Unlisted));
    }
}
