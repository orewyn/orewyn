//! The packets of swinging, digging, using, the held slot and custom
//! payloads, as neutral client actions.

use loam_model::{ClientAction, Dig, DigStage, Face, Hand, Payload, UseItem, UseOnBlock};
use loam_protocol::generated::play::Serverbound;
use loam_protocol::generated::types::{BlockFace, InteractionHand, PlayerActionKind};
use loam_protocol::{Position, VarInt};

/// The action that a packet reports, if it is one of these.
pub(crate) fn action(packet: &Serverbound) -> Option<ClientAction> {
    Some(match packet {
        Serverbound::Punch(_) => ClientAction::Swing,
        Serverbound::PlayerAction(p) => ClientAction::Dig(Dig {
            stage: stage(p.action)?,
            block: block(p.pos),
            face: face_of(p.face)?,
        }),
        Serverbound::UseItemOn(u) => ClientAction::UseOnBlock(UseOnBlock {
            hand: hand(u.hand)?,
            block: block(u.hit.pos),
            face: face(u.hit.face)?,
            cursor: [u.hit.cursor_x, u.hit.cursor_y, u.hit.cursor_z],
            inside: u.hit.inside,
        }),
        Serverbound::UseItem(u) => ClientAction::UseItem(UseItem {
            hand: hand(u.hand)?,
            rotation: [u.y_rot, u.x_rot],
        }),
        Serverbound::SetCarriedItem(s) => {
            ClientAction::HeldSlot(u8::try_from(s.slot).ok().filter(|s| *s < 9)?)
        }
        Serverbound::CustomPayload(p) => ClientAction::Payload(Payload {
            channel: p.channel.as_str().to_owned(),
            data: p.data.to_vec(),
        }),
        _ => return None,
    })
}

/// The sequence number of a packet after which the client predicts a change
/// of blocks.
pub(crate) fn sequence(packet: &Serverbound) -> Option<VarInt> {
    match packet {
        Serverbound::PlayerAction(p) => stage(p.action).map(|_| p.sequence),
        Serverbound::UseItemOn(u) => Some(u.sequence),
        Serverbound::UseItem(u) => Some(u.sequence),
        _ => None,
    }
}

/// The dig stages of `player_action`; it also drops and swaps items, which
/// are no digging.
fn stage(kind: PlayerActionKind) -> Option<DigStage> {
    match kind {
        PlayerActionKind::StartDestroyBlock => Some(DigStage::Start),
        PlayerActionKind::AbortDestroyBlock => Some(DigStage::Abort),
        PlayerActionKind::StopDestroyBlock => Some(DigStage::Finish),
        _ => None,
    }
}

fn hand(h: InteractionHand) -> Option<Hand> {
    match h {
        InteractionHand::MainHand => Some(Hand::Main),
        InteractionHand::OffHand => Some(Hand::Off),
        _ => None,
    }
}

fn face(f: BlockFace) -> Option<Face> {
    match f {
        BlockFace::Down => Some(Face::Down),
        BlockFace::Up => Some(Face::Up),
        BlockFace::North => Some(Face::North),
        BlockFace::South => Some(Face::South),
        BlockFace::West => Some(Face::West),
        BlockFace::East => Some(Face::East),
        _ => None,
    }
}

/// `player_action` writes the face as a number.
fn face_of(id: u8) -> Option<Face> {
    [
        Face::Down,
        Face::Up,
        Face::North,
        Face::South,
        Face::West,
        Face::East,
    ]
    .get(usize::from(id))
    .copied()
}

fn block(p: Position) -> [i32; 3] {
    [p.x(), p.y(), p.z()]
}
