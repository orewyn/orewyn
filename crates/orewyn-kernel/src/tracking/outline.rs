//! The glowing outlines that plugins give entities for some viewers
//! ([ADR-0383](../../../../docs/adr/ADR-0383-plugins-outline-entities-for-viewers.md)).

use std::collections::BTreeMap;

use uuid::Uuid;

use super::rules::{Resolved, Rules, Subject};
use super::scene::Player;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Outline, PlayerCommand};

/// The rules of the outlines, and what each viewer was last told.
#[derive(Debug, Default)]
pub(super) struct Outlines {
    /// A colour with the number of the call that set it, so that the last call wins.
    rules: Rules<Option<(u64, u8)>>,
    calls: u64,
    told: BTreeMap<(EntityId, EntityId), Outline>,
}

impl Outlines {
    pub(super) fn set(
        &mut self,
        plugin: &str,
        viewer: Option<Uuid>,
        subject: &Subject,
        color: Option<u8>,
    ) -> bool {
        self.calls += 1;
        let value = color.map(|c| (self.calls, c));
        self.rules.set(plugin, viewer, subject, value)
    }

    pub(super) fn unload(&mut self, gone: &str) {
        self.rules.unload(gone);
    }

    pub(super) fn drop_plugin(&mut self, plugin: &str) {
        self.rules.drop_plugin(plugin);
    }
}

impl State {
    /// Tells each viewer the outlines that began, changed or ended. A viewer gets none of
    /// what is hidden from it, so this follows the resolving of the hidden.
    pub(super) fn show_outlines(&mut self, players: &[Player]) {
        let resolved: Resolved<_> = self.resolve_rules(&self.tracking.outlines.rules, players);
        let hidden = &self.tracking.hidden;
        let mut now = BTreeMap::new();
        for ((viewer, entity), value) in resolved {
            let Some((_, color)) = value else {
                continue;
            };
            if hidden.hides(viewer, entity) {
                continue;
            }
            if let Some(name) = self.team_name_of(viewer, entity) {
                now.insert((viewer, entity), Outline { name, color });
            }
        }
        let told = std::mem::replace(&mut self.tracking.outlines.told, now.clone());
        // Ends go first: a new entity may take the name of an old one.
        for (&(viewer, entity), _) in told.iter().filter(|(k, _)| !now.contains_key(k)) {
            self.send_command(viewer, PlayerCommand::Outline(entity.0, None));
        }
        for (key, outline) in now {
            if told.get(&key) != Some(&outline) {
                let command = PlayerCommand::Outline(key.1.0, Some(outline));
                self.send_command(key.0, command);
            }
        }
    }

    /// What a team names an entity by: a player's or an NPC's name, else the UUID.
    fn team_name_of(&self, viewer: EntityId, entity: EntityId) -> Option<String> {
        // The viewer has a player who looks like something else by its UUID.
        if let Some(uuid) = self.disguised_uuid(viewer, entity) {
            return Some(uuid.to_string());
        }
        if let Some(e) = self.entities.all.get(&entity) {
            return Some(e.uuid.to_string());
        }
        if let Some((uuid, look)) = self.tracking.npcs.look(entity) {
            // A team names a player by its name and anything else by its UUID.
            let player = look.form.kind.is_none();
            return Some(if player {
                look.name.clone()
            } else {
                uuid.to_string()
            });
        }
        Some(self.player_name(entity)).filter(|n| !n.is_empty())
    }
}
