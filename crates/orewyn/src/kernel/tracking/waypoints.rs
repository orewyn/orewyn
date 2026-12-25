//! The locator bar: which players each client is told about, and how precisely, as vanilla's
//! `ServerWaypointManager` does
//! ([ADR i0416](../../../../../docs/adr/i0416-waypoints-are-worked-out-each-tick.md)).
//!
//! `ponytail:` every pair of players is looked at in every tick. Upgrade path: only the pairs
//! of which one moved, when it shows up in tick times.

use std::collections::BTreeMap;

use crate::model::{Tracked, WaypointChange, WaypointIcon, WaypointOp, WaypointTarget};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::game_rules::LOCATOR_BAR;

mod beacon;

use beacon::Beacon;

use super::deliver::Outbox;
use super::scene::Player;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What on the head takes a player off the bar.
// ponytail: by item, not by the item's attribute modifiers, which the instance does not
// read. Upgrade path: the `waypoint_transmit_range` attribute, once players have attributes.
const HIDING_HEADS: [&str; 8] = [
    "minecraft:carved_pumpkin",
    "minecraft:creeper_head",
    "minecraft:dragon_head",
    "minecraft:piglin_head",
    "minecraft:player_head",
    "minecraft:skeleton_skull",
    "minecraft:wither_skeleton_skull",
    "minecraft:zombie_head",
];

/// What one client was last told about one player.
#[derive(Debug, Clone)]
struct Connection {
    world: String,
    icon: WaypointIcon,
    target: WaypointTarget,
}

/// What the kernel keeps for the locator bar.
#[derive(Debug, Default)]
pub(super) struct Waypoints {
    /// By receiver, then source.
    told: BTreeMap<(EntityId, EntityId), (uuid::Uuid, Connection)>,
    /// The icons that differ from the default.
    icons: BTreeMap<EntityId, WaypointIcon>,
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

    /// The players of a world who are on the locator bar, by name.
    pub(crate) fn waypoints_of(&mut self, world: &str) -> Vec<EntityId> {
        let players = self.tracked_players();
        let beacons = self.beacons(&players);
        let on = beacons
            .iter()
            .filter(|b| b.transmits && b.player.world == world);
        on.map(|b| b.player.entity).collect()
    }

    fn beacons<'a>(&self, players: &'a [Player]) -> Vec<Beacon<'a>> {
        players
            .iter()
            .map(|p| {
                let position = p.position.block();
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "a block coordinate; saturates"
                )]
                let block = position.map(|v| v.floor() as i32);
                let stance = p.body.stance;
                let flies = self
                    .worlds
                    .client_of(p.entity)
                    .is_some_and(|c| c.abilities.flying);
                // Only a body that crouches hides: not one that flies, swims or glides.
                let crouches = stance.sneaking && !flies && !stance.swimming && !stance.gliding;
                let head = self.tracking.bodies.head(p.entity);
                let covered = head.is_some_and(|s| HIDING_HEADS.contains(&s.kind.name.as_str()));
                Beacon {
                    player: p,
                    position,
                    block,
                    chunk: ChunkPos::of_block(block[0], block[2]),
                    transmits: !crouches && !covered,
                }
            })
            .collect()
    }

    /// Tells each client what changed on its locator bar.
    // complexity: 22, from before the limit (#1446)
    pub(super) fn show_waypoints(&mut self, players: &[Player], out: &mut Outbox) {
        let view = i64::from(self.player_settings.view_distance.clamp(2, 32));
        let beacons = self.beacons(players);
        let mut told = std::mem::take(&mut self.tracking.waypoints.told);
        let mut kept = BTreeMap::new();
        for receiver in &beacons {
            let me = receiver.player.entity;
            let world = &receiver.player.world;
            if !self.rules_of(world).bool(LOCATOR_BAR) {
                continue;
            }
            for source in &beacons {
                let id = source.player.entity;
                let seen = id != me
                    && source.player.world == *world
                    && source.transmits
                    && self.sees_entity(me, id)
                    // Spectators see everyone, and only they see spectators.
                    && (receiver.spectates() || !source.spectates());
                if !seen {
                    continue;
                }
                let icon = self.waypoint_icon(id);
                let old = told.remove(&(me, id));
                // Another world or another look starts again, as vanilla: gone, then new.
                let restarts = |(_, c): &(_, Connection)| c.world != *world || c.icon != icon;
                if let Some((uuid, _)) = old.as_ref().filter(|o| restarts(o)) {
                    out.then(me, untrack(*uuid));
                }
                let same = old.filter(|o| !restarts(o));
                let (op, target) = match &same {
                    Some((_, c)) => receiver.next(source, c.target, view),
                    None => (WaypointOp::Track, receiver.target_of(source, view)),
                };
                let moved = same.is_none_or(|(_, c)| c.target != target);
                let uuid = source.player.uuid;
                if moved || op == WaypointOp::Track {
                    let change = WaypointChange {
                        op,
                        uuid,
                        icon: icon.clone(),
                        target,
                    };
                    out.then(me, Tracked::Waypoint(Box::new(change)));
                }
                let connection = Connection {
                    world: world.clone(),
                    icon,
                    target,
                };
                kept.insert((me, id), (uuid, connection));
            }
        }
        // What is left is no longer shown. A client that left has no queue to tell.
        for ((me, _), (uuid, _)) in told {
            out.first(me).push(untrack(uuid));
        }
        self.tracking.waypoints.told = kept;
    }

    /// Drops what is kept for a player who left.
    pub(crate) fn forget_waypoints(&mut self, player: EntityId) {
        let waypoints = &mut self.tracking.waypoints;
        waypoints.icons.remove(&player);
        waypoints
            .told
            .retain(|&(receiver, _), _| receiver != player);
    }
}
