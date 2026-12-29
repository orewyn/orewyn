//! What a client sees another player hold, wear, swing and mine.

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::types::{InteractionHand, ItemStack, SwingAnimationType};

use crate::tools::testclient::others::Other;

pub(crate) fn gesture(packet: &Clientbound) -> Option<Other> {
    Some(match packet {
        Clientbound::SetEquipment(e) => {
            let item = |stack: &ItemStack| match stack {
                ItemStack::Stack { item, .. } => Some(item.0),
                ItemStack::Empty => None,
            };
            let slots = e.slots.items().iter();
            Other::Equipped {
                id: e.entity.0,
                slots: slots.map(|(slot, stack)| (*slot, item(stack))).collect(),
            }
        }
        Clientbound::RotateHead(h) => {
            Other::HeadTurned(h.entity_id.0, f32::from(h.y_head_rot.0) * 360.0 / 256.0)
        }
        Clientbound::DamageEvent(d) => Other::Damaged(d.entity_id.0),
        Clientbound::SwingAnimation(s) => Other::Swung {
            id: s.entity.0,
            off_hand: s.hand == InteractionHand::OffHand,
            animation: match s.animation.kind {
                SwingAnimationType::None => 0,
                SwingAnimationType::Whack => 1,
                SwingAnimationType::Stab => 2,
            },
            duration: s.animation.duration.0,
        },
        Clientbound::BlockDestruction(d) => Other::Cracked {
            id: d.id.0,
            block: [d.pos.x(), d.pos.y(), d.pos.z()],
            stage: d.progress,
        },
        _ => return None,
    })
}
