//! The teleport that moves a player within its world, and the turn that only rotates it.

use super::Control;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::others::Others;
use crate::edge::states::world::teleport_to;
use crate::model::ViewTurn;
use crate::protocol::VarInt;
use crate::protocol::generated::play::clientbound::{PlayerLookAt, PlayerRotation};
use crate::protocol::generated::types::{EntityAnchor, LookAtEntity};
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

/// Turns the player by parts or towards something; its client does the sums.
pub(super) async fn turn_view(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    others: &Others,
    view: ViewTurn,
) -> Result<(), EdgeError> {
    match view {
        ViewTurn::Rotate {
            rotation: [y_rot, x_rot],
            relative: [relative_y, relative_x],
        } => {
            io.send(&PlayerRotation {
                y_rot,
                relative_y,
                x_rot,
                relative_x,
            })
            .await
        }
        ViewTurn::LookAt {
            from_eyes,
            at: [x, y, z],
            entity,
        } => {
            // One that the client does not show is looked at by the point.
            let entity = entity.and_then(|(uuid, eyes)| {
                Some(LookAtEntity {
                    entity_id: VarInt(others.entity_of(ctx, uuid)?),
                    anchor: anchor(eyes),
                })
            });
            io.send(&PlayerLookAt {
                from_anchor: anchor(from_eyes),
                x,
                y,
                z,
                entity,
            })
            .await
        }
    }
}

const fn anchor(eyes: bool) -> EntityAnchor {
    if eyes {
        EntityAnchor::Eyes
    } else {
        EntityAnchor::Feet
    }
}
