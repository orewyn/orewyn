//! The players whom plugins show some viewers as something else
//! ([ADR-3725](../../../../docs/adr/ADR-3725-plugins-show-a-player-as-another-entity.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use uuid::Uuid;

use super::rules::{MAX_SUBJECTS, Resolved, Rules, Subject};
use super::scene::Player;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::DisguiseChange;
use crate::model::{Disguise, PlayerCommand};

/// What a plugin said, ordered by the number of the call, so that the last call wins.
#[derive(Debug, Clone)]
struct Said {
    call: u64,
    look: Arc<Disguise>,
}

impl PartialEq for Said {
    fn eq(&self, other: &Self) -> bool {
        self.call == other.call
    }
}

impl Eq for Said {}

impl PartialOrd for Said {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Said {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.call.cmp(&other.call)
    }
}

/// The rules of the disguises, and what each viewer was last told.
#[derive(Debug, Default)]
pub(crate) struct Disguises {
    rules: Rules<Option<Said>>,
    calls: u64,
    /// By viewer and player.
    told: BTreeMap<(EntityId, EntityId), Said>,
    /// Those whose client makes the entity again at this pass.
    redraw: BTreeSet<(EntityId, EntityId)>,
}

impl Disguises {
    pub(super) fn drop_plugin(&mut self, plugin: &str) {
        self.rules.drop_plugin(plugin);
    }

    /// Ends every disguise of a player who left.
    pub(crate) fn forget(&mut self, player: Uuid) {
        self.rules.forget(&Subject::Player(player));
    }

    pub(super) fn redraws(&self, viewer: EntityId, entity: EntityId) -> bool {
        self.redraw.contains(&(viewer, entity))
    }
}

impl State {
    /// Applies what a plugin asked, unless it was turned off or a player left meanwhile.
    pub(crate) fn apply_disguise(&mut self, change: DisguiseChange) {
        if !self.plugin_runs(&change.plugin) {
            return;
        }
        let uuid = |entity: EntityId| {
            let mut players = self.players.iter();
            players.find(|(_, e)| **e == entity).map(|(uuid, _)| *uuid)
        };
        let viewer = match change.viewer.map(uuid) {
            Some(None) => return,
            viewer => viewer.flatten(),
        };
        let Some(player) = uuid(change.player) else {
            return;
        };
        let disguises = &mut self.tracking.disguises;
        disguises.calls += 1;
        let call = disguises.calls;
        let said = change.look.map(|look| Said { call, look });
        let subject = Subject::Player(player);
        if !disguises.rules.set(&change.plugin, viewer, &subject, said) {
            tracing::warn!(
                plugin.id = change.plugin,
                minecraft.operation.limit = MAX_SUBJECTS,
                "too many disguised"
            );
        }
    }

    /// Tells each viewer the disguises that began, changed or ended, and has its client make
    /// those players again at this pass. It goes ahead of the spawns.
    pub(super) fn show_disguises(&mut self, players: &[Player]) {
        let resolved: Resolved<_> = self.resolve_rules(&self.tracking.disguises.rules, players);
        let now: BTreeMap<_, _> = resolved
            .into_iter()
            .filter_map(|(key, said)| Some((key, said?)))
            .collect();
        self.tracking.disguises.redraw.clear();
        let told = std::mem::replace(&mut self.tracking.disguises.told, now.clone());
        let ended = told.keys().filter(|key| !now.contains_key(key));
        let mut changes: Vec<_> = ended.map(|&key| (key, None)).collect();
        let new = now
            .iter()
            .filter(|&(key, said)| told.get(key) != Some(said));
        changes.extend(new.map(|(&key, said)| (key, Some(Arc::clone(&said.look)))));
        for ((viewer, player), look) in changes {
            self.tracking.disguises.redraw.insert((viewer, player));
            self.send_command(viewer, PlayerCommand::Disguise(player.0, look));
        }
    }

    /// The UUID of `entity` when `viewer` sees it as something that is no player.
    pub(super) fn disguised_uuid(&self, viewer: EntityId, entity: EntityId) -> Option<Uuid> {
        let said = self.tracking.disguises.told.get(&(viewer, entity))?;
        said.look.form.kind?;
        let mut players = self.players.iter();
        players.find(|(_, e)| **e == entity).map(|(uuid, _)| *uuid)
    }
}
