//! What the client says of the vehicle that it steers.

use uuid::Uuid;

use crate::edge::context::EdgeContext;
use crate::model::{ClientChange, Steering};
use crate::protocol::generated::play::Serverbound;

/// Tells the kernel of a move of the vehicle or of its paddles.
pub(super) fn tell(ctx: &EdgeContext, me: Uuid, packet: &Serverbound) {
    let change = match packet {
        Serverbound::MoveVehicle(p) => {
            let to = &p.moving_to;
            ClientChange::Steering(Steering {
                position: [to.position.x, to.position.y, to.position.z],
                yaw: to.y_rot,
                pitch: to.x_rot,
                on_ground: p.on_ground,
            })
        }
        Serverbound::PaddleBoat(p) => ClientChange::Paddling {
            left: p.left,
            right: p.right,
        },
        _ => return,
    };
    ctx.link.client(me, change);
}
