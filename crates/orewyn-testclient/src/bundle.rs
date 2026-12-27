//! The client side of a bundle.

use crate::protocol::VarInt;
use crate::protocol::generated::play::serverbound::BundleItemSelected;

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

impl TestClient {
    /// Scrolls in the bundle in a slot, to the stack at `index`.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn select_in_bundle(&mut self, slot: i32, index: i32) -> Result<(), ClientError> {
        self.send_packet(&BundleItemSelected {
            slot: VarInt(slot),
            index: VarInt(index),
        })
        .await
    }
}
