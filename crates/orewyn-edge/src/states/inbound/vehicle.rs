//! What the client says of the vehicle that it steers.

use uuid::Uuid;

use crate::edge::context::EdgeContext;
use crate::model::{Acted, ClientAction, ClientChange, HeldKeys, Ride, Steering, VehicleMove};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::types::PlayerInputFlags;

/// Tells the kernel which movement keys the client holds.
pub(super) fn keys(ctx: &EdgeContext, me: Uuid, input: &PlayerInputFlags) {
    let held = HeldKeys {
        forward: input.forward,
        backward: input.backward,
        left: input.left,
        right: input.right,
        jump: input.jump,
        sneak: input.shift,
        sprint: input.sprint,
    };
    ctx.link.client(me, ClientChange::Keys(held));
}

/// Tells the kernel of a move of the vehicle or of its paddles.
pub(super) fn tell(ctx: &EdgeContext, me: Uuid, packet: &Serverbound) {
    match packet {
        Serverbound::MoveVehicle(p) => {
            let to = &p.moving_to;
            let moved = ClientAction::VehicleMove(Box::new(VehicleMove {
                to: Steering {
                    position: [to.position.x, to.position.y, to.position.z],
                    yaw: to.y_rot,
                    pitch: to.x_rot,
                    on_ground: p.on_ground,
                },
                ride: Ride::default(),
            }));
            // A move to no number, or out of the world, is dropped.
            if let Some(taken) = Acted::new(me, moved) {
                ctx.link.acted(taken);
            }
        }
        Serverbound::PaddleBoat(p) => ctx.link.client(
            me,
            ClientChange::Paddling {
                left: p.left,
                right: p.right,
            },
        ),
        _ => {}
    }
}
