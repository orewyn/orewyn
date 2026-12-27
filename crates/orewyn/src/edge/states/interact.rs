//! The packets of swinging, digging, using, the held slot and custom
//! payloads, as neutral client actions.

use crate::edge::components::ComponentCodec;
use crate::model::Effect;
use crate::model::{ClientAction, Dig, DigStage, Face, Hand, Payload, UseItem, UseOnBlock};
use crate::protocol::Position;
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::types::{
    BlockFace, ClientCommandAction, InteractionHand, PlayerActionKind,
};

/// The action that a packet reports, if it is one of these.
pub(crate) fn action(codec: &ComponentCodec, packet: &Serverbound) -> Option<ClientAction> {
    Some(match packet {
        Serverbound::Punch(_) => ClientAction::Swing,
        Serverbound::SelectTrade(s) => ClientAction::SelectTrade(u32::try_from(s.index.0).ok()?),
        Serverbound::BundleItemSelected(s) => ClientAction::SelectInBundle {
            slot: s.slot.0,
            index: s.index.0,
        },
        Serverbound::SetBeacon(b) => ClientAction::SetBeacon {
            primary: b.primary.and_then(|id| effect(id.0)),
            secondary: b.secondary.and_then(|id| effect(id.0)),
        },
        Serverbound::ClientCommand(c) if c.action == ClientCommandAction::RequestStats => {
            ClientAction::RequestStatistics
        }
        Serverbound::ClientCommand(c) if c.action == ClientCommandAction::PerformRespawn => {
            ClientAction::Respawn
        }
        Serverbound::PlayerAction(p) => match p.action {
            PlayerActionKind::SwapItemWithOffhand => ClientAction::SwapHands,
            PlayerActionKind::DropItem => ClientAction::Drop { all: false },
            PlayerActionKind::DropAllItems => ClientAction::Drop { all: true },
            PlayerActionKind::ReleaseUseItem => ClientAction::ReleaseItem,
            PlayerActionKind::Stab => ClientAction::Stab,
            kind => ClientAction::Dig(Dig {
                stage: stage(kind)?,
                block: block(p.pos),
                face: face_of(p.face)?,
                sequence: p.sequence.0,
            }),
        },
        Serverbound::UseItemOn(u) => ClientAction::UseOnBlock(UseOnBlock {
            hand: hand(u.hand),
            block: block(u.hit.pos),
            face: face(u.hit.face),
            cursor: [u.hit.cursor_x, u.hit.cursor_y, u.hit.cursor_z],
            inside: u.hit.inside,
            sequence: u.sequence.0,
        }),
        Serverbound::UseItem(u) => ClientAction::UseItem(UseItem {
            hand: hand(u.hand),
            rotation: [u.y_rot, u.x_rot],
            sequence: u.sequence.0,
        }),
        Serverbound::SetCarriedItem(s) => {
            ClientAction::HeldSlot(u8::try_from(s.slot).ok().filter(|s| *s < 9)?)
        }
        Serverbound::SetCreativeModeSlot(s) => ClientAction::CreativeSlot {
            slot: s.slot,
            item: super::items::creative(codec, &s.item),
        },
        Serverbound::PickItemFromBlock(p) => ClientAction::PickBlock {
            pos: block(p.pos),
            data: p.include_data,
        },
        Serverbound::EditBook(b) => ClientAction::EditBook {
            slot: b.slot.0,
            pages: b.pages.iter().map(|p| p.as_str().to_owned()).collect(),
            title: b.title.as_ref().map(|t| t.as_str().to_owned()),
        },
        Serverbound::CustomPayload(p) => ClientAction::Payload(Payload {
            channel: p.channel.as_str().to_owned(),
            data: p.data.to_vec(),
        }),
        _ => return None,
    })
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

fn hand(h: InteractionHand) -> Hand {
    match h {
        InteractionHand::MainHand => Hand::Main,
        InteractionHand::OffHand => Hand::Off,
    }
}

fn face(f: BlockFace) -> Face {
    match f {
        BlockFace::Down => Face::Down,
        BlockFace::Up => Face::Up,
        BlockFace::North => Face::North,
        BlockFace::South => Face::South,
        BlockFace::West => Face::West,
        BlockFace::East => Face::East,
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

/// The effect with this ID in the mob effect registry.
fn effect(id: i32) -> Option<Effect> {
    Effect::ALL.get(usize::try_from(id).ok()?).copied()
}
