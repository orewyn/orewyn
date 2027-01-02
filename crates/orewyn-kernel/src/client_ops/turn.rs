//! Turns a player where it is: its position, velocity and vehicle stay.

use crate::kernel::commands::toward;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{Facing, ViewAsk};
use crate::model::{PlayerCommand, ViewTurn};
use uuid::Uuid;

/// A point, and the entity there with whether the look is at its eyes.
type Faced = ([f64; 3], Option<(Uuid, bool)>);

impl State {
    /// Keeps where the player now looks, and tells its client to turn. The client works
    /// out the same turn from where it really is, and says the result with its next move.
    pub(super) fn turn_view(&mut self, player: EntityId, ask: ViewAsk) {
        let Some(old) = self.activity.positions.get(&player).copied() else {
            return;
        };
        if self.deaths.is_dead(player) {
            return;
        }
        let (rotation, command) = match ask {
            ViewAsk::Rotate { rotation, relative } => {
                let now = [old.yaw, old.pitch];
                let [yaw, pitch] = [0, 1].map(|i| {
                    if relative[i] {
                        now[i] + rotation[i]
                    } else {
                        rotation[i]
                    }
                });
                // As the client keeps it.
                let turned = [yaw, pitch.clamp(-90.0, 90.0)];
                // An older proxy reads the plain turn.
                let command = if relative == [false; 2] {
                    PlayerCommand::Turn(rotation)
                } else {
                    PlayerCommand::TurnView(ViewTurn::Rotate { rotation, relative })
                };
                (turned, command)
            }
            ViewAsk::Face { from_eyes, target } => {
                let Some((at, entity)) = self.faced(player, target) else {
                    return;
                };
                let above = if from_eyes {
                    self.eye_height(player)
                } else {
                    0.0
                };
                let from = [old.x, old.y + above, old.z];
                let look = ViewTurn::LookAt {
                    from_eyes,
                    at,
                    entity,
                };
                (toward(from, at), PlayerCommand::TurnView(look))
            }
        };
        self.set_position(player, old.moved(None, Some(rotation)));
        self.send_command(player, command);
    }

    /// The point that `target` is at, and which entity it is. `None`
    /// when no player or entity of the player's world has the UUID.
    fn faced(&self, player: EntityId, target: Facing) -> Option<Faced> {
        let (uuid, eyes) = match target {
            Facing::Point(at) => return Some((at, None)),
            Facing::Entity { uuid, eyes } => (uuid, eyes),
        };
        let id = self.any_by_uuid(uuid).or_else(|| self.chunked_id(uuid))?;
        let (world, [x, y, z], _) = self.place_of(id)?;
        if self.members.get(&player) != Some(&world) {
            return None;
        }
        let above = if eyes { self.eye_height(id) } else { 0.0 };
        Some(([x, y + above, z], Some((uuid, eyes))))
    }
}
