//! Building: what a creative player puts in the hotbar, and the block changes that the client
//! applies to its copy of the chunks.

use crate::protocol::generated::play::Clientbound;
use std::time::Duration;

use crate::protocol::generated::play::serverbound::{
    KeepAlive, PickItemFromBlock, SetCreativeModeSlot, SetStructureBlock, SetTestBlock,
    TestInstanceBlockAction,
};
use crate::protocol::generated::types::{
    DataComponent, TestBlockMode, TestInstanceAction, TestInstanceData, UntrustedComponentPatch,
    UntrustedItemStack,
};
use crate::protocol::{BoundedString, Delimited, Patch, Position, VarInt};
use orewyn_shared::world::ChunkPos;

use crate::tools::testclient::chunks::{View, block_entities};
use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

impl TestClient {
    /// Reads play packets until the block at `at` is `state`, and looks after each one: a
    /// state that lasts only a few ticks is not missed by a client that reads late. `false`
    /// when `time` ends.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn wait_for_block(
        &mut self,
        [x, y, z]: [i32; 3],
        state: u32,
        time: Duration,
    ) -> Result<bool, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        while self.block_at(x, y, z) != Some(state) {
            match tokio::time::timeout_at(deadline, self.recv_play()).await {
                Err(_) => return Ok(false),
                Ok(packet) => {
                    if let Clientbound::KeepAlive(k) = packet? {
                        self.send_packet(&KeepAlive { id: k.id }).await?;
                    }
                }
            }
        }
        Ok(true)
    }

    /// Puts one item of the item registry ID `item` in an inventory slot, as a creative client
    /// does. The hotbar is slots 36 to 44.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn set_creative_slot(&mut self, slot: i16, item: i32) -> Result<(), ClientError> {
        self.set_creative_stack(slot, item, 1, Vec::new()).await
    }

    /// Puts `count` of an item with changed `components` in an inventory slot, as a creative
    /// client does.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn set_creative_stack(
        &mut self,
        slot: i16,
        item: i32,
        count: i32,
        components: Vec<DataComponent>,
    ) -> Result<(), ClientError> {
        self.send_packet(&SetCreativeModeSlot {
            slot,
            item: UntrustedItemStack::Stack {
                count: VarInt(count),
                item: VarInt(item),
                components: UntrustedComponentPatch {
                    changes: Patch {
                        added: components.into_iter().map(Delimited).collect(),
                        removed: Vec::new(),
                    },
                },
            },
        })
        .await
    }

    /// Presses the pick key on a block. `include_data` asks for its block entity data too,
    /// which only a creative client does.
    ///
    /// # Errors
    ///
    /// Fails if the position is out of range or the write fails.
    pub async fn pick_block(
        &mut self,
        at: [i32; 3],
        include_data: bool,
    ) -> Result<(), ClientError> {
        let pos = position(at)?;
        self.send_packet(&PickItemFromBlock { pos, include_data })
            .await
    }

    /// Sets the mode and the message of a test block, as its screen does.
    ///
    /// # Errors
    ///
    /// Fails if the position or the message does not fit or the write fails.
    pub async fn set_test_block(
        &mut self,
        at: [i32; 3],
        mode: TestBlockMode,
        message: &str,
    ) -> Result<(), ClientError> {
        let message = BoundedString::new(message.to_owned())
            .map_err(|e| ClientError::Unexpected(e.to_string()))?;
        self.send_packet(&SetTestBlock {
            pos: position(at)?,
            mode,
            message,
        })
        .await
    }

    /// Sends a structure block's screen.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn set_structure_block(
        &mut self,
        screen: &SetStructureBlock,
    ) -> Result<(), ClientError> {
        self.send_packet(screen).await
    }

    /// Presses a button of a test instance block's screen.
    ///
    /// # Errors
    ///
    /// Fails if the position does not fit or the write fails.
    pub async fn test_instance_action(
        &mut self,
        at: [i32; 3],
        action: TestInstanceAction,
        data: TestInstanceData,
    ) -> Result<(), ClientError> {
        self.send_packet(&TestInstanceBlockAction {
            pos: position(at)?,
            action,
            data,
        })
        .await
    }
}

fn position([x, y, z]: [i32; 3]) -> Result<Position, ClientError> {
    Position::new(x, y, z).map_err(|e| ClientError::Unexpected(e.to_string()))
}

impl View {
    /// Applies a block update of one block or of one chunk section.
    pub(crate) fn update(&mut self, packet: &Clientbound) {
        match packet {
            Clientbound::BlockUpdate(u) => {
                let at = [u.pos.x(), u.pos.y(), u.pos.z()];
                self.set(at, u.block_state.0.cast_unsigned());
            }
            Clientbound::BlockEntityData(p) => block_entities::apply(&mut self.chunks, p),
            Clientbound::SetSimulationDistance(d) => self.simulation = Some(d.distance.0),
            Clientbound::Cooldown(c) => {
                let group = c.cooldown_group.to_string();
                self.cooldowns.insert(group, c.duration.0);
            }
            Clientbound::SectionBlocksUpdate(u) => {
                // x in bits 42 to 63, z in bits 20 to 41, y in bits 0 to 19, each signed.
                let p = u.section_pos;
                let part = |v: i64| i32::try_from(v).unwrap_or(0) << 4;
                let base = [part(p >> 42), part(p << 44 >> 44), part(p << 22 >> 42)];
                for change in u.changes.iter() {
                    let low = |shift: u32| i32::try_from((change.0 >> shift) & 15).unwrap_or(0);
                    let at = [base[0] + low(8), base[1] + low(0), base[2] + low(4)];
                    self.set(at, u32::try_from(change.0 >> 12).unwrap_or(0));
                }
            }
            _ => {}
        }
    }

    fn set(&mut self, [x, y, z]: [i32; 3], state: u32) {
        if let Some(chunk) = self.chunks.get_mut(&ChunkPos::of_block(x, z)) {
            chunk.set_block(x, y, z, state);
        }
    }
}
