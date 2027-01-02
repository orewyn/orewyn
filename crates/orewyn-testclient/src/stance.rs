//! What a client says about its own body.

use crate::protocol::generated::play::serverbound::{PlayerAction, PlayerCommand, PlayerInput};
use crate::protocol::generated::types::{PlayerActionKind, PlayerCommandKind, PlayerInputFlags};
use crate::protocol::{Position, VarInt};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

const NO_KEYS: PlayerInputFlags = PlayerInputFlags {
    forward: false,
    backward: false,
    left: false,
    right: false,
    jump: false,
    shift: false,
    sprint: false,
};

impl TestClient {
    /// Holds or releases the sneak key, with no other key held.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn sneak(&mut self, on: bool) -> Result<(), ClientError> {
        self.hold_keys(PlayerInputFlags {
            shift: on,
            ..NO_KEYS
        })
        .await
    }

    /// Holds or releases the forward key, with no other key held.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn push_forward(&mut self, on: bool) -> Result<(), ClientError> {
        self.hold_keys(PlayerInputFlags {
            forward: on,
            ..NO_KEYS
        })
        .await
    }

    /// Says which movement keys are held.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn hold_keys(&mut self, input: PlayerInputFlags) -> Result<(), ClientError> {
        self.send_packet(&PlayerInput { input }).await
    }

    /// Lets go of the jump key on a mount, having charged the bar this far, of 100.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn ride_jump(&mut self, charge: i32) -> Result<(), ClientError> {
        self.send_packet(&PlayerCommand {
            entity: VarInt(0),
            action: PlayerCommandKind::StartRidingJump,
            data: VarInt(charge),
        })
        .await
    }

    /// Lets go of the item in use.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn release_use_item(&mut self, sequence: i32) -> Result<(), ClientError> {
        self.send_packet(&PlayerAction {
            action: PlayerActionKind::ReleaseUseItem,
            pos: Position::default(),
            face: 0,
            sequence: VarInt(sequence),
        })
        .await
    }

    /// Starts or stops sprinting.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn sprint(&mut self, on: bool) -> Result<(), ClientError> {
        let action = if on {
            PlayerCommandKind::StartSprinting
        } else {
            PlayerCommandKind::StopSprinting
        };
        self.player_command(action).await
    }

    /// Presses the button that leaves the bed.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn leave_bed(&mut self) -> Result<(), ClientError> {
        self.player_command(PlayerCommandKind::StopSleeping).await
    }

    /// Starts gliding with an elytra.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn glide(&mut self) -> Result<(), ClientError> {
        self.player_command(PlayerCommandKind::StartFallFlying)
            .await
    }

    /// Presses the key that trades the items of the two hands.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn swap_hands(&mut self) -> Result<(), ClientError> {
        self.send_packet(&PlayerAction {
            action: PlayerActionKind::SwapItemWithOffhand,
            pos: Position::default(),
            face: 0,
            sequence: VarInt(0),
        })
        .await
    }

    /// Presses the inventory key on a vehicle, which opens the screen of a mount or the
    /// chest of a boat.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn open_vehicle_inventory(&mut self) -> Result<(), ClientError> {
        self.player_command(PlayerCommandKind::OpenInventory).await
    }

    async fn player_command(&mut self, action: PlayerCommandKind) -> Result<(), ClientError> {
        self.send_packet(&PlayerCommand {
            entity: VarInt(0),
            action,
            data: VarInt(0),
        })
        .await
    }
}
