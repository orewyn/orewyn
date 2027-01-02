//! The locator bar: which players each client is told about, and how precisely, as vanilla's
//! `ServerWaypointManager` does. A pair of players is looked at only when something that it is
//! worked out from changed
//! ([ADR-0577](../../../../docs/adr/ADR-0577-the-locator-bar-looks-only-at-pairs-that-changed.md)).
//!
//! `ponytail:` what was told is a square table of all players, and a row whose receiver moved
//! is looked at whole. Upgrade path: a table for each world, when the players of many worlds
//! make it large.

use crate::model::{
    PlayerWaypoint, Tracked, WaypointChange, WaypointIcon, WaypointOp, WaypointTarget,
};

mod beacon;
mod roster;

use roster::{Known, Row};

use super::outbox::Outbox;
use super::scene::Player;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What the kernel keeps for the locator bar.
#[derive(Debug, Default)]
pub(super) struct Waypoints {
    told: roster::Roster,
    /// The icons that differ from the default.
    icons: crate::kernel::tracked::Tracked<WaypointIcon>,
}

/// Takes a waypoint off a client's bar.
fn untrack(uuid: uuid::Uuid) -> Tracked {
    Tracked::Waypoint(Box::new(WaypointChange {
        op: WaypointOp::Untrack,
        uuid,
        icon: WaypointIcon::default(),
        target: WaypointTarget::Empty,
    }))
}

impl Waypoints {
    /// The players whose row was handed out to be changed.
    pub(crate) fn take_touched(&mut self, into: &mut std::collections::BTreeSet<EntityId>) {
        self.icons.take_touched(into);
    }
}

impl State {
    /// The icon of a player's waypoint.
    pub(crate) fn waypoint_icon(&self, player: EntityId) -> WaypointIcon {
        let icons = &self.tracking.waypoints.icons;
        icons.get(&player).cloned().unwrap_or_default()
    }

    /// Changes the icon of a player's waypoint. Clients are told in the next tick.
    pub(crate) fn set_waypoint_icon(&mut self, player: EntityId, icon: WaypointIcon) {
        let icons = &mut self.tracking.waypoints.icons;
        if icon == WaypointIcon::default() {
            icons.remove(&player);
        } else {
            icons.insert(player, icon);
        }
    }

    /// A player's waypoint, for plugins to read.
    pub(crate) fn waypoint_of(&self, player: EntityId) -> PlayerWaypoint {
        let body = self.bodies.get(&player).copied().unwrap_or_default();
        PlayerWaypoint {
            transmits: self.transmits(player, body.stance),
            icon: self.waypoint_icon(player),
        }
    }

    /// The players of a world who are on the locator bar, by name.
    pub(crate) fn waypoints_of(&mut self, world: &str) -> Vec<EntityId> {
        let players = self.tracked_players();
        let on = players
            .iter()
            .filter(|p| p.world == world && self.beacon(p).transmits);
        on.map(|p| p.entity).collect()
    }

    /// Tells each client what changed on its locator bar.
    pub(super) fn show_waypoints(&mut self, players: &[Player], out: &mut Outbox) {
        let view = i64::from(self.player_settings.view_distance.clamp(2, 32));
        let mut told = std::mem::take(&mut self.tracking.waypoints.told);
        self.note_changes(&mut told, players, view);
        let movers = told.movers();
        for (r, row) in told.rows.iter_mut().enumerate() {
            let Some(receiver) = told.known.get(r) else {
                continue;
            };
            if std::mem::take(&mut row.whole) || receiver.change.any() {
                for (s, source) in told.known.iter().enumerate() {
                    self.look_at((receiver, source), (row, s), view, out);
                }
            } else {
                for &s in &movers {
                    if let Some(source) = told.known.get(s) {
                        self.look_at((receiver, source), (row, s), view, out);
                    }
                }
            }
        }
        told.drop_gone();
        self.tracking.waypoints.told = told;
    }

    /// Looks at one pair: tells the receiver what changed about the source, and keeps what it
    /// was told.
    fn look_at(
        &self,
        (receiver, source): (&Known, &Known),
        (row, s): (&mut Row, usize),
        view: i64,
        out: &mut Outbox,
    ) {
        let (me, id) = (receiver.entity, source.entity);
        let Some(slot) = row.told.get_mut(s) else {
            return;
        };
        let seen = receiver.on
            && id != me
            && source.here
            && source.world_id == receiver.world_id
            && source.at.transmits
            && self.sees_entity(me, id)
            // Spectators see everyone, and only they see spectators.
            && (receiver.at.spectates || !source.at.spectates);
        let mut old = slot.take();
        if !seen {
            // No longer shown. A client that left has no queue to tell.
            if old.is_some() {
                out.first(me).push(untrack(source.uuid));
            }
            return;
        }
        // Another world or another look starts again, as vanilla: gone, then new.
        if old.is_some() && (receiver.change.world || source.change.icon) {
            out.then(me, untrack(source.uuid));
            old = None;
        }
        let (op, target) = match old {
            Some(told) => receiver.at.next(&source.at, told, view),
            None => (WaypointOp::Track, receiver.at.target_of(&source.at, view)),
        };
        if old != Some(target) || op == WaypointOp::Track {
            let change = WaypointChange {
                op,
                uuid: source.uuid,
                icon: source.icon.clone().unwrap_or_default(),
                target,
            };
            out.then(me, Tracked::Waypoint(Box::new(change)));
        }
        row.whole |= receiver.at.restless(&source.at, target, view);
        *slot = Some(target);
    }

    /// Drops what is kept for a player who left.
    pub(crate) fn forget_waypoints(&mut self, player: EntityId) {
        let waypoints = &mut self.tracking.waypoints;
        waypoints.icons.remove(&player);
        waypoints.told.forget(player);
    }
}
