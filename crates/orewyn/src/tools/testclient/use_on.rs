//! Using the held item on a block, as a player does to place a block or to click one.

use crate::protocol::VarInt;
use crate::protocol::generated::play::serverbound::UseItemOn;
use crate::protocol::generated::types::{BlockFace, BlockHit, InteractionHand};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::interact::position;

impl TestClient {
    /// Uses the held item on a face of the block at `[x, y, z]`: what a
    /// client sends to place a block. The cursor is the middle of the face.
    ///
    /// # Errors
    ///
    /// Fails if the position does not fit or the write fails.
    pub async fn use_item_on(
        &mut self,
        block: [i32; 3],
        face: BlockFace,
        sequence: i32,
    ) -> Result<(), ClientError> {
        self.use_item_on_at(block, face, 1.0, sequence).await
    }

    /// Uses the held item on the side of a block at `height` above its bottom, as a player
    /// who aims there does.
    ///
    /// # Errors
    ///
    /// As for [`Self::use_item_on`].
    pub async fn use_item_on_at(
        &mut self,
        block: [i32; 3],
        face: BlockFace,
        height: f32,
        sequence: i32,
    ) -> Result<(), ClientError> {
        self.use_hand_on(InteractionHand::MainHand, block, face, height, sequence)
            .await
    }

    /// As [`Self::use_item_on`], with either hand.
    ///
    /// # Errors
    ///
    /// As for [`Self::use_item_on`].
    pub async fn use_hand_on(
        &mut self,
        hand: InteractionHand,
        block: [i32; 3],
        face: BlockFace,
        height: f32,
        sequence: i32,
    ) -> Result<(), ClientError> {
        let hit = BlockHit {
            pos: position(block)?,
            face,
            cursor_x: 0.5,
            cursor_y: height,
            cursor_z: 0.5,
            inside: false,
            world_border: false,
        };
        self.send_packet(&UseItemOn {
            hand,
            hit,
            sequence: VarInt(sequence),
        })
        .await
    }
}
