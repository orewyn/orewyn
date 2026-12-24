//! What a client sees another player hold, wear, swing and mine.

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::types::{InteractionHand, ItemStack};

use crate::tools::testclient::others::Other;

pub(crate) fn gesture(packet: &Clientbound) -> Option<Other> {
    Some(match packet {
        Clientbound::SetEquipment(e) => {
            let item = |stack: &ItemStack| match stack {
                ItemStack::Stack { item, .. } => Some(item.0),
                ItemStack::Empty | _ => None,
            };
            let slots = e.slots.items().iter();
            Other::Equipped {
                id: e.entity.0,
                slots: slots.map(|(slot, stack)| (*slot, item(stack))).collect(),
            }
        }
        Clientbound::SwingAnimation(s) => Other::Swung {
            id: s.entity.0,
            off_hand: s.hand == InteractionHand::OffHand,
        },
        Clientbound::BlockDestruction(d) => Other::Cracked {
            id: d.id.0,
            block: [d.pos.x(), d.pos.y(), d.pos.z()],
            stage: d.progress,
        },
        _ => return None,
    })
}
