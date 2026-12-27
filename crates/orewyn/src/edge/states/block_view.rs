//! Changed blocks and light to the client: one block, or all of a chunk section at once
//! ([ADR-0147](../../../../docs/adr/ADR-0147-block-changes-apply-in-the-kernel.md)).

use std::collections::BTreeMap;

use crate::model::ChunkChange;
use crate::protocol::generated::play::clientbound::{
    BlockChangedAck, BlockUpdate, LightUpdate, SectionBlocksUpdate,
};
use crate::protocol::{Position, PrefixedVec, VarInt, VarLong, marker};
use orewyn_shared::world::{BlockRegistry, ChunkLight, SectionLight};

use crate::edge::chunk_wire::{block_entity_update as update, chunk_biomes, light_data};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// One block change: its position and new state.
type Block = ([i32; 3], u32);

/// The sequence number up to which the client's block changes are handled.
pub(crate) async fn ack(io: &mut Io<marker::Play>, sequence: i32) -> Result<(), EdgeError> {
    io.send(&BlockChangedAck {
        sequence: VarInt(sequence),
    })
    .await
}

async fn block(io: &mut Io<marker::Play>, ([x, y, z], state): Block) -> Result<(), EdgeError> {
    let pos = Position::new(x, y, z).map_err(|e| EdgeError::Setup(e.to_string()))?;
    let block_state = VarInt(i32::try_from(state).unwrap_or(0));
    io.send(&BlockUpdate { pos, block_state }).await
}

/// Single block updates.
pub(crate) async fn blocks(io: &mut Io<marker::Play>, list: &[Block]) -> Result<(), EdgeError> {
    for b in list {
        block(io, *b).await?;
    }
    Ok(())
}

/// The position of a chunk section as `section_blocks_update` packs it.
fn section_pos(x: i32, y: i32, z: i32) -> i64 {
    let part = |v: i32, bits: u32| i64::from(v) & ((1 << bits) - 1);
    (part(x, 22) << 42) | (part(z, 22) << 20) | part(y, 20)
}

/// The changes of a chunk that the client has: biomes, blocks by chunk section, then light.
pub(crate) async fn changes(
    io: &mut Io<marker::Play>,
    change: &ChunkChange,
    reg: Option<&BlockRegistry>,
) -> Result<(), EdgeError> {
    if change.biomes {
        io.send(&chunk_biomes(&change.chunk)?).await?;
    }
    let mut sections: BTreeMap<i32, Vec<Block>> = BTreeMap::new();
    for b in &change.blocks {
        sections.entry(b.0[1] >> 4).or_default().push(*b);
    }
    for (y, list) in sections {
        if let [one] = list.as_slice() {
            block(io, *one).await?;
            continue;
        }
        let entries = list
            .iter()
            .map(|([x, y, z], state)| {
                let at = (i64::from(x & 15) << 8) | (i64::from(z & 15) << 4) | i64::from(y & 15);
                VarLong((i64::from(*state) << 12) | at)
            })
            .collect();
        io.send(&SectionBlocksUpdate {
            section_pos: section_pos(change.chunk.pos.x, y, change.chunk.pos.z),
            changes: PrefixedVec::new(entries)
                .map_err(|_| EdgeError::Setup("section update".into()))?,
        })
        .await?;
    }
    for at in &change.entities {
        if let Some(packet) = update(&change.chunk, reg, *at)? {
            io.send(&packet).await?;
        }
    }
    light(io, change).await
}

/// The changed light sections of a chunk.
async fn light(io: &mut Io<marker::Play>, change: &ChunkChange) -> Result<(), EdgeError> {
    if change.sky_light == 0 && change.block_light == 0 {
        return Ok(());
    }
    // Sections that did not change stay unlit in the copy, which sends nothing for them.
    let only = |layer: &[SectionLight], mask: u64| {
        layer
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let changed = i < 64 && mask & (1 << i) != 0;
                if changed {
                    s.clone()
                } else {
                    SectionLight::Unlit
                }
            })
            .collect()
    };
    let chunk = &change.chunk;
    let changed = ChunkLight {
        sky: only(&chunk.light.sky, change.sky_light),
        block: only(&chunk.light.block, change.block_light),
    };
    io.send(&LightUpdate {
        x: VarInt(chunk.pos.x),
        z: VarInt(chunk.pos.z),
        light: light_data(&changed, chunk.dimension.sky_light)?,
    })
    .await
}
