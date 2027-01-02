//! A spectator that views through an entity: the camera, the follow and the ways out
//! ([ADR-0323](../../../docs/adr/ADR-0323-spectator-camera.md)). Plugins hear when a view begins
//! and why it ends ([ADR-3736](../../../docs/adr/ADR-3736-plugins-hear-spectator-views.md)).

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::kernel::events::wire::{Teleport, TeleportCause};
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{ClientAction, GameMode};

mod views;

/// The height of the eyes of a standing player.
const EYES: f64 = 1.62;
/// Vanilla's entity reach of 3 blocks and the 3 blocks of slack it gives a spectator.
const REACH: f64 = 6.0;
/// The types that vanilla does not let a click pick.
const UNPICKABLE: [&str; 7] = [
    "item",
    "experience_orb",
    "marker",
    "area_effect_cloud",
    "block_display",
    "item_display",
    "text_display",
];

/// The camera of one spectator.
#[derive(Debug)]
pub(crate) struct Camera {
    /// The spectator.
    pub player: Uuid,
    /// What it views through.
    pub target: Uuid,
    /// The entity that its client has been told to view through.
    pub shown: Option<EntityId>,
}

/// The spectators that view through an entity, by their own entity.
pub(crate) type Cameras = BTreeMap<EntityId, Camera>;

/// Where a camera target is now.
pub(crate) struct Spot {
    /// The ID that tracking knows it by.
    pub tracked: EntityId,
    pub world: String,
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Whether a click can pick it.
    pickable: bool,
}

impl State {
    /// A player, entity or NPC by its UUID. `ponytail:` falling blocks have a UUID of
    /// their own numbering and are not found; upgrade path: make them store entities.
    pub(crate) fn spot(&self, uuid: Uuid) -> Option<Spot> {
        if let Some(&player) = self.players.get(&uuid) {
            let p = self.activity.positions.get(&player)?;
            return Some(Spot {
                tracked: player,
                world: self.members.get(&player)?.clone(),
                position: p.block(),
                rotation: [p.yaw, p.pitch],
                pickable: true,
            });
        }
        if let Some((id, e)) = self.entities.find(uuid) {
            let name = e.kind.info().filter(|k| k.range > 0)?.name;
            return Some(Spot {
                tracked: id,
                world: e.world().clone(),
                position: e.position,
                rotation: e.rotation,
                pickable: !UNPICKABLE.contains(&name),
            });
        }
        let (world, npc) = self.npcs.find(uuid)?;
        Some(Spot {
            tracked: self.tracking.npcs.id(uuid)?,
            world: world.to_owned(),
            position: npc.position,
            rotation: npc.rotation,
            pickable: true,
        })
    }

    /// A spectator clicked an entity: as vanilla, it must be near and inside the border.
    /// `ponytail:` every target has the box of a player; upgrade path: the box of its type.
    pub(crate) fn pick_camera(&mut self, player: EntityId, target: Uuid) {
        if self.game_mode(player) != GameMode::Spectator {
            return;
        }
        let Some(spot) = self.spot(target).filter(|s| s.pickable) else {
            return;
        };
        let Some(from) = self.activity.positions.get(&player).map(Position::block) else {
            return;
        };
        let [x, y, z] = spot.position;
        let dx = ((from[0] - x).abs() - 0.3).max(0.0);
        let eyes = from[1] + EYES;
        let dy = eyes - eyes.clamp(y, y + 1.8);
        let dz = ((from[2] - z).abs() - 0.3).max(0.0);
        let near = dx.mul_add(dx, dy.mul_add(dy, dz * dz)) <= REACH * REACH;
        let inside = self
            .bounds_of(player)
            .is_none_or(|b| b.contains_box(x, z, x, z));
        if near && inside && self.members.get(&player) == Some(&spot.world) {
            self.view_through(player, target);
        }
    }

    /// The spectator menu: go to where an entity is, in any world.
    pub(crate) fn teleport_to_entity(&mut self, player: EntityId, target: Uuid) {
        if self.game_mode(player) != GameMode::Spectator {
            return;
        }
        if let Some(spot) = self.spot_for(player, target) {
            let to = Teleport {
                world: spot.world,
                position: spot.position,
                rotation: spot.rotation,
                cause: TeleportCause::SpectatorMenu,
                moves: true,
                seamless: false,
            };
            self.ask_teleport(player, to);
        }
    }

    /// The click and the menu pick of a spectator. Neither raises an event.
    pub(crate) fn spectator_action(&mut self, player: EntityId, action: &ClientAction) -> bool {
        match *action {
            ClientAction::Spectate(target) => self.pick_camera(player, target),
            ClientAction::TeleportToEntity(target) => self.teleport_to_entity(player, target),
            _ => return false,
        }
        true
    }

    /// A player that is being set back, or views through an entity, does not move itself.
    pub(crate) fn ignores_moves(&self, player: EntityId) -> bool {
        self.actions.held.contains_key(&player) || self.cameras.contains_key(&player)
    }
}
