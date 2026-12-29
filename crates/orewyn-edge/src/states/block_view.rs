//! Changed blocks and light to the client: one block, or all of a chunk section at once
//! ([ADR-0147](../../../../docs/adr/ADR-0147-block-changes-apply-in-the-kernel.md)).

use std::collections::BTreeMap;

use crate::edge::states::position::position;
use crate::model::ChunkChange;
use crate::protocol::generated::play::clientbound::{
    BlockChangedAck, BlockUpdate, LightUpdate, SectionBlocksUpdate,
};
use crate::protocol::{PrefixedVec, VarInt, VarLong, marker};

use crate::edge::chunk_wire::{block_entity_update as update, changed_light, chunk_biomes};
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::frames::Frames;

/// One block change: its position and new state.
type Block = ([i32; 3], u32);

/// The sequence number up to which the client's block changes are handled.
pub(crate) async fn ack(io: &mut Io<marker::Play>, sequence: i32) -> Result<(), EdgeError> {
    io.send(&BlockChangedAck {
        sequence: VarInt(sequence),
    })
    .await
}

fn block((at, state): Block) -> Result<BlockUpdate, EdgeError> {
    let pos = position(at)?;
    let block_state = VarInt(i32::try_from(state).unwrap_or(0));
    Ok(BlockUpdate { pos, block_state })
}

/// Single block updates.
pub(crate) async fn blocks(io: &mut Io<marker::Play>, list: &[Block]) -> Result<(), EdgeError> {
    for b in list {
        io.send(&block(*b)?).await?;
    }
    Ok(())
}

/// The position of a chunk section as `section_blocks_update` packs it.
fn section_pos(x: i32, y: i32, z: i32) -> i64 {
    let part = |v: i32, bits: u32| i64::from(v) & ((1 << bits) - 1);
    (part(x, 22) << 42) | (part(z, 22) << 20) | part(y, 20)
}

/// The changes of a chunk that the client has: biomes, blocks by chunk section, block
/// entities, then light. Every client that gets the same change shares the frames.
pub(crate) fn change_frames(ctx: &EdgeContext, change: &ChunkChange) -> Result<Vec<u8>, EdgeError> {
    let mut frames = Frames::new(ctx);
    if change.biomes {
        frames.push(&chunk_biomes(&change.chunk)?);
    }
    let mut sections: BTreeMap<i32, Vec<Block>> = BTreeMap::new();
    for b in &change.blocks {
        sections.entry(b.0[1] >> 4).or_default().push(*b);
    }
    for (y, list) in sections {
        if let [one] = list.as_slice() {
            frames.push(&block(*one)?);
            continue;
        }
        let entries = list
            .iter()
            .map(|([x, y, z], state)| {
                let at = (i64::from(x & 15) << 8) | (i64::from(z & 15) << 4) | i64::from(y & 15);
                VarLong((i64::from(*state) << 12) | at)
            })
            .collect();
        frames.push(&SectionBlocksUpdate {
            section_pos: section_pos(change.chunk.pos.x, y, change.chunk.pos.z),
            changes: PrefixedVec::new(entries)
                .map_err(|_| EdgeError::Setup("section update".into()))?,
        });
    }
    for at in &change.entities {
        if let Some(packet) = update(&change.chunk, ctx.settings.blocks.as_deref(), *at)? {
            frames.push(&packet);
        }
    }
    light(&mut frames, change)?;
    Ok(frames.bytes)
}

/// The changed light sections of a chunk.
fn light(frames: &mut Frames<'_>, change: &ChunkChange) -> Result<(), EdgeError> {
    if change.sky_light == 0 && change.block_light == 0 {
        return Ok(());
    }
    let chunk = &change.chunk;
    let changed = (change.sky_light, change.block_light);
    frames.push(&LightUpdate {
        x: VarInt(chunk.pos.x),
        z: VarInt(chunk.pos.z),
        light: changed_light(&chunk.light, chunk.dimension.sky_light, changed)?,
    });
    Ok(())
}
