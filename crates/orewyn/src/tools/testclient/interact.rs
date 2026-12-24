//! What a player does in play: swing, dig, use, change the held slot, send a
//! custom payload, fly, and answer the instance's teleports and pings.

use crate::protocol::generated::play::serverbound::ClientCommand;
use crate::protocol::generated::play::serverbound::{
    AcceptTeleportation, ChangeGameMode, Chat, ChatCommand, CommandSuggestion, CustomPayload,
    PlayerAbilities, PlayerAction, Pong, Punch, SetCarriedItem, UseItem, UseItemOn,
};
use crate::protocol::generated::types::ClientCommandAction;
use crate::protocol::generated::types::{
    BlockFace, BlockHit, GameType, InteractionHand, LastSeenUpdate, PlayerActionKind,
};
use crate::protocol::{BoundedString, FixedBitSet, Identifier, Position, RestBytes, VarInt};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

impl TestClient {
    /// Confirms a teleport, as a vanilla client does once it moved there.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn confirm_teleport(
        &mut self,
        id: i32,
        (x, y, z): (f64, f64, f64),
    ) -> Result<(), ClientError> {
        self.send_packet(&AcceptTeleportation {
            id: VarInt(id),
            x,
            y,
            z,
            y_rot: 0.0,
            x_rot: 0.0,
        })
        .await
    }

    /// Sends a chat message, unsigned, as a client with no chat session does.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn say(&mut self, message: &str) -> Result<(), ClientError> {
        self.send_packet(&Chat {
            message: BoundedString::truncated(message),
            timestamp: 0,
            salt: 0,
            signature: None,
            last_seen: LastSeenUpdate {
                offset: VarInt(0),
                acknowledged: FixedBitSet::default(),
                checksum: 0,
            },
        })
        .await
    }

    /// Runs a command, typed without its `/`.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn command(&mut self, line: &str) -> Result<(), ClientError> {
        self.send_packet(&ChatCommand {
            command: BoundedString::truncated(line),
        })
        .await
    }

    /// Asks for a game mode as the vanilla mode switcher (F3+F4) does: 0 is
    /// survival, 1 creative, 2 adventure and 3 spectator.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or an unknown number.
    pub async fn ask_game_mode(&mut self, mode: u8) -> Result<(), ClientError> {
        let mode = match mode {
            0 => GameType::Survival,
            1 => GameType::Creative,
            2 => GameType::Adventure,
            3 => GameType::Spectator,
            other => return Err(ClientError::Unexpected(format!("game mode {other}"))),
        };
        self.send_packet(&ChangeGameMode { mode }).await
    }

    /// Asks for completions of a line that starts with `/`.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn complete(&mut self, line: &str) -> Result<(), ClientError> {
        self.send_packet(&CommandSuggestion {
            id: VarInt(1),
            command: BoundedString::truncated(line),
        })
        .await
    }

    /// Answers a ping.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn pong(&mut self, id: i32) -> Result<(), ClientError> {
        self.send_packet(&Pong { id }).await
    }

    /// Tells the instance that the player starts or stops flying.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn set_flying(&mut self, flying: bool) -> Result<(), ClientError> {
        let flags = if flying { 2 } else { 0 };
        self.send_packet(&PlayerAbilities { flags }).await
    }

    /// Asks for the statistics, as opening the statistics screen does.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn request_statistics(&mut self) -> Result<(), ClientError> {
        let action = ClientCommandAction::RequestStats;
        self.send_packet(&ClientCommand { action }).await
    }

    /// Swings the arm at nothing.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn swing(&mut self) -> Result<(), ClientError> {
        self.send_packet(&Punch).await
    }

    /// Starts, aborts or finishes digging the block at `[x, y, z]`.
    ///
    /// # Errors
    ///
    /// Fails if the position does not fit or the write fails.
    pub async fn dig(
        &mut self,
        action: PlayerActionKind,
        block: [i32; 3],
        face: BlockFace,
        sequence: i32,
    ) -> Result<(), ClientError> {
        self.send_packet(&PlayerAction {
            action,
            pos: position(block)?,
            face: face_id(face),
            sequence: VarInt(sequence),
        })
        .await
    }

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
        let hit = BlockHit {
            pos: position(block)?,
            face,
            cursor_x: 0.5,
            cursor_y: 1.0,
            cursor_z: 0.5,
            inside: false,
            world_border: false,
        };
        self.send_packet(&UseItemOn {
            hand: InteractionHand::MainHand,
            hit,
            sequence: VarInt(sequence),
        })
        .await
    }

    /// Uses the held item in the air, looking along `(yaw, pitch)`.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn use_item(
        &mut self,
        hand: InteractionHand,
        (yaw, pitch): (f32, f32),
        sequence: i32,
    ) -> Result<(), ClientError> {
        self.send_packet(&UseItem {
            hand,
            sequence: VarInt(sequence),
            y_rot: yaw,
            x_rot: pitch,
        })
        .await
    }

    /// Selects a hotbar slot, 0 to 8.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn select_slot(&mut self, slot: i16) -> Result<(), ClientError> {
        self.send_packet(&SetCarriedItem { slot }).await
    }

    /// Sends a custom payload on `channel`.
    ///
    /// # Errors
    ///
    /// Fails if the channel is no identifier, the data is too long or the
    /// write fails.
    pub async fn custom_payload(&mut self, channel: &str, data: &[u8]) -> Result<(), ClientError> {
        let unexpected = |e: &dyn std::fmt::Display| ClientError::Unexpected(e.to_string());
        self.send_packet(&CustomPayload {
            channel: Identifier::new(channel).map_err(|e| unexpected(&e))?,
            data: RestBytes::new(data.to_vec()).map_err(|e| unexpected(&e))?,
        })
        .await
    }
}

fn position([x, y, z]: [i32; 3]) -> Result<Position, ClientError> {
    Position::new(x, y, z).map_err(|e| ClientError::Unexpected(e.to_string()))
}

/// The face's number, which `player_action` writes as one byte.
fn face_id(face: BlockFace) -> u8 {
    match face {
        BlockFace::Up => 1,
        BlockFace::North => 2,
        BlockFace::South => 3,
        BlockFace::West => 4,
        BlockFace::East => 5,
        _ => 0,
    }
}
