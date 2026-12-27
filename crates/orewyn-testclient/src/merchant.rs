//! The screen of a villager.

use crate::protocol::VarInt;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::clientbound::MerchantOffers;
use crate::protocol::generated::play::serverbound::SelectTrade;

use super::{ClientError, TestClient};

/// Keeps the list that `packet` shows.
pub(super) fn keep(last: &mut Option<MerchantOffers>, packet: &Clientbound) {
    if let Clientbound::MerchantOffers(offers) = packet {
        *last = Some(offers.clone());
    }
}

impl TestClient {
    /// The list of the villager's screen last shown, with the level and experience of the
    /// villager.
    #[must_use]
    pub fn merchant_offers(&self) -> Option<&MerchantOffers> {
        self.merchant.as_ref()
    }

    /// Picks the offer of a number in the list of the open screen.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn select_trade(&mut self, index: i32) -> Result<(), ClientError> {
        self.send_packet(&SelectTrade {
            index: VarInt(index),
        })
        .await
    }
}
