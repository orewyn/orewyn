//! The teleport that moves a player within its world, and the turn that only rotates it.

use super::Control;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::teleport_to;
use crate::protocol::generated::play::clientbound::PlayerRotation;
use crate::protocol::marker;

impl Control {
    /// Whether a move packet from the client counts.
    pub(crate) const fn takes_moves(&self) -> bool {
        self.awaiting.is_none()
    }

    pub(super) async fn teleport(
        &mut self,
        io: &mut Io<marker::Play>,
        at: [f64; 3],
        rotation: [f32; 2],
    ) -> Result<(), EdgeError> {
        self.awaiting = Some(self.teleports + 1);
        self.place.at = Some(at);
        teleport_to(io, at, rotation, &mut self.teleports).await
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
