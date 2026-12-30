//! What a client does in a fight, and reads of one.

use std::time::Duration;

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::{Attack, ClientCommand, Interact};
use crate::protocol::generated::types::{ClientCommandAction, InteractionHand};
use crate::protocol::{LpVec3, VarInt};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

use super::{Fought, fought};

impl TestClient {
    /// Attacks an entity, and swings the arm as a client does after it.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn attack(&mut self, entity: i32) -> Result<(), ClientError> {
        self.send_packet(&Attack {
            entity: VarInt(entity),
        })
        .await?;
        self.swing().await
    }

    /// Uses an entity with a hand, as a right click on it does.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn use_entity(
        &mut self,
        entity: i32,
        hand: InteractionHand,
    ) -> Result<(), ClientError> {
        self.use_entity_at(entity, hand, 0.0).await
    }

    /// Uses an entity with a hand, `height` above its feet.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn use_entity_at(
        &mut self,
        entity: i32,
        hand: InteractionHand,
        height: f64,
    ) -> Result<(), ClientError> {
        self.send_packet(&Interact {
            entity: VarInt(entity),
            hand,
            location: LpVec3::from_xyz(0.0, height, 0.0),
            secondary_action: false,
        })
        .await
    }

    /// Presses the button of the death screen.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn respawn(&mut self) -> Result<(), ClientError> {
        let action = ClientCommandAction::PerformRespawn;
        self.send_packet(&ClientCommand { action }).await
    }

    /// What the fight shows within `time`. Keep-alives are answered; other packets are
    /// dropped.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn fought_for(&mut self, time: Duration) -> Result<Vec<Fought>, ClientError> {
        let deadline = crate::after(time);
        let mut out = Vec::new();
        while let Some(packet) = self.next_play_by(deadline).await? {
            if let Some(f) = fought(&packet) {
                out.push(f);
                if let Clientbound::SetHealth(h) = packet {
                    out.push(Fought::Food {
                        food: h.food.0,
                        saturation: h.saturation,
                    });
                }
            }
        }
        Ok(out)
    }
}
