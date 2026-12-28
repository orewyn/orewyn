//! The players as the last tick left them, what changed about each since, and what each was
//! told about the others.

use std::collections::BTreeSet;

use uuid::Uuid;

use crate::model::{WaypointIcon, WaypointTarget};
use orewyn_shared::world::game_rules::LOCATOR_BAR;

use super::beacon::Beacon;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tracking::hidden::Unseen;
use crate::kernel::tracking::scene::Player;

/// What changed about a player since the last tick.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Change {
    /// Anything that a pair with this player is worked out from.
    pub(super) other: bool,
    pub(super) world: bool,
    pub(super) icon: bool,
}

impl Change {
    pub(super) fn any(self) -> bool {
        self.other || self.world || self.icon
    }
}

/// One player of the locator bar.
#[derive(Debug)]
pub(super) struct Known {
    pub(super) entity: EntityId,
    pub(super) uuid: Uuid,
    world: String,
    /// Equal for players of one world, for this tick.
    pub(super) world_id: usize,
    /// `None` is the default.
    pub(super) icon: Option<WaypointIcon>,
    pub(super) at: Beacon,
    /// Whether its world has the locator bar on.
    pub(super) on: bool,
    /// Whether the player is still tracked.
    pub(super) here: bool,
    pub(super) change: Change,
}

/// What one client was told: a target for each player, in the order of [`Roster::known`].
#[derive(Debug, Default)]
pub(super) struct Row {
    pub(super) told: Vec<Option<WaypointTarget>>,
    /// Whether every pair of the row is looked at in the next tick.
    pub(super) whole: bool,
}

/// The players of the locator bar, by entity, and what each was told.
#[derive(Debug, Default)]
pub(super) struct Roster {
    pub(super) known: Vec<Known>,
    pub(super) rows: Vec<Row>,
    /// The view distance of the last tick.
    view: i64,
    /// Who did not see whom in the last tick.
    unseen: BTreeSet<(EntityId, EntityId)>,
}

impl Roster {
    /// The places of the players about whom something changed.
    pub(super) fn movers(&self) -> Vec<usize> {
        let known = self.known.iter().enumerate();
        known
            .filter(|(_, k)| k.change.any())
            .map(|(i, _)| i)
            .collect()
    }

    /// Drops the players who are gone, once all are told.
    pub(super) fn drop_gone(&mut self) {
        for at in (0..self.known.len()).rev() {
            if self.known.get(at).is_some_and(|k| !k.here) {
                self.known.remove(at);
                self.rows.remove(at);
                for row in &mut self.rows {
                    row.told.remove(at);
                }
            }
        }
    }

    /// Forgets what one client was told: its player left.
    pub(super) fn forget(&mut self, player: EntityId) {
        let found = self.known.binary_search_by_key(&player, |k| k.entity);
        if let Some(row) = found.ok().and_then(|at| self.rows.get_mut(at)) {
            row.told.fill(None);
            row.whole = true;
        }
    }

    /// Makes a place for a new player.
    fn insert(&mut self, at: usize, player: Known) {
        for row in &mut self.rows {
            row.told.insert(at, None);
        }
        self.known.insert(at, player);
        let row = Row {
            told: vec![None; self.known.len()],
            whole: false,
        };
        self.rows.insert(at, row);
    }

    /// Takes what a player is now, in `world` and with `icon`, which are copied only when
    /// they changed. Returns the next place.
    fn update(
        &mut self,
        at: usize,
        mut now: Known,
        world: &str,
        icon: Option<&WaypointIcon>,
    ) -> usize {
        match self.known.get_mut(at) {
            Some(old) if old.entity == now.entity => {
                now.change = Change {
                    other: !now.at.same(&old.at) || now.on != old.on,
                    world: old.world != world,
                    icon: old.icon.as_ref() != icon,
                };
                now.world = std::mem::take(&mut old.world);
                now.icon = old.icon.take();
                if now.change.world {
                    world.clone_into(&mut now.world);
                }
                if now.change.icon {
                    now.icon = icon.cloned();
                }
                *old = now;
            }
            _ => {
                now.change.other = true;
                world.clone_into(&mut now.world);
                now.icon = icon.cloned();
                self.insert(at, now);
            }
        }
        at + 1
    }

    /// Notes what changed that is not about one player: the view distance, and who does not
    /// see whom.
    fn look_again(&mut self, unseen: &Unseen, view: i64) {
        if std::mem::replace(&mut self.view, view) != view {
            for k in &mut self.known {
                k.change.other = true;
            }
        }
        if unseen.keys().eq(self.unseen.iter()) {
            return;
        }
        let now: BTreeSet<_> = unseen.keys().copied().collect();
        for &(viewer, _) in now.symmetric_difference(&self.unseen) {
            let found = self.known.binary_search_by_key(&viewer, |k| k.entity);
            if let Some(row) = found.ok().and_then(|at| self.rows.get_mut(at)) {
                row.whole = true;
            }
        }
        self.unseen = now;
    }

    /// Marks those before `entity`, from `at` on, as gone. Returns the place of `entity`.
    fn gone_before(&mut self, mut at: usize, entity: Option<EntityId>) -> usize {
        while let Some(k) = self.known.get_mut(at)
            && entity.is_none_or(|e| k.entity < e)
        {
            (k.here, k.on, k.at.transmits) = (false, false, false);
            k.change.other = true;
            at += 1;
        }
        at
    }
}

impl State {
    /// Brings the roster to this tick and marks what changed since the last.
    pub(super) fn note_changes(&mut self, roster: &mut Roster, players: &[Player], view: i64) {
        // The rule of each world that has players.
        let mut worlds: Vec<(&str, bool)> = Vec::new();
        let mut at = 0;
        for p in players {
            let found = worlds.iter().position(|(w, _)| *w == p.world);
            let world_id = found.unwrap_or_else(|| {
                worlds.push((&p.world, self.rules_of(&p.world).bool(LOCATOR_BAR)));
                worlds.len() - 1
            });
            let now = Known {
                entity: p.entity,
                uuid: p.uuid,
                world: String::new(),
                world_id,
                icon: None,
                at: self.beacon(p),
                on: worlds.get(world_id).is_some_and(|w| w.1),
                here: true,
                change: Change::default(),
            };
            at = roster.gone_before(at, Some(p.entity));
            let icon = self.tracking.waypoints.icons.get(&p.entity);
            at = roster.update(at, now, &p.world, icon);
        }
        roster.gone_before(at, None);
        roster.look_again(&self.tracking.hidden.unseen, view);
    }
}
