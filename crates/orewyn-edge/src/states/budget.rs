//! The size budget of packets that carry item data or NBT from a client
//! ([ADR-0154](../../../../docs/adr/ADR-0154-size-budget-for-client-data.md)).

use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::serverbound::{
    ContainerButtonClick, ContainerClick, ContainerSlotStateChanged, CustomClickAction,
    SetCreativeModeSlot,
};
use crate::protocol::{DecodeError, DecodeErrorKind, DecodeResult, Packet as _};

/// The longest body of such a packet, vanilla's NBT budget.
const BUDGET: usize = 2 * 1024 * 1024;

/// Decodes a play packet, and refuses one with item data or NBT that is over
/// the budget before anything of it is decoded.
pub(crate) fn decode(id: i32, body: &[u8]) -> DecodeResult<Serverbound> {
    let carries = [
        SetCreativeModeSlot::ID,
        ContainerButtonClick::ID,
        ContainerSlotStateChanged::ID,
        ContainerClick::ID,
        CustomClickAction::ID,
    ];
    if body.len() > BUDGET && carries.contains(&id) {
        return Err(DecodeError::new(DecodeErrorKind::TooLong {
            what: "a packet with item data",
            len: body.len() as u64,
            max: BUDGET as u64,
        }));
    }
    Serverbound::decode(id, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packet_with_item_data_over_the_budget_is_refused_before_it_is_decoded() {
        let body = vec![0; BUDGET + 1];
        let refused = decode(SetCreativeModeSlot::ID, &body).map_err(|e| e.kind().clone());
        assert!(matches!(refused, Err(DecodeErrorKind::TooLong { .. })));
    }
}
