//! The teleport that moves a player within its world, and the turn that only rotates it.

use super::Control;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::protocol::generated::play::clientbound::{PlayerPosition, PlayerRotation};
use crate::protocol::generated::types::{PositionMoveRotation, Vec3d};
use crate::protocol::{VarInt, marker};

impl Control {
    /// Whether a move packet from the client counts.
    pub(crate) const fn takes_moves(&self) -> bool {
        self.awaiting.is_none()
    }

    pub(super) async fn teleport(
        &mut self,
        io: &mut Io<marker::Play>,
        [x, y, z]: [f64; 3],
        [y_rot, x_rot]: [f32; 2],
    ) -> Result<(), EdgeError> {
        self.teleports += 1;
        self.awaiting = Some(self.teleports);
        io.send(&PlayerPosition {
            id: VarInt(self.teleports),
            change: PositionMoveRotation {
                position: Vec3d { x, y, z },
                delta_movement: Vec3d {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                y_rot,
                x_rot,
            },
            relatives: 0,
        })
        .await
    }

    /// Turns the player, without a setback.
    pub(super) async fn turn(
        &self,
        io: &mut Io<marker::Play>,
        [y_rot, x_rot]: [f32; 2],
    ) -> Result<(), EdgeError> {
        io.send(&PlayerRotation {
            y_rot,
            relative_y: false,
            x_rot,
            relative_x: false,
        })
        .await
    }
}
