//! The fake blocks of one client: sent when they change, sent again with each chunk, and
//! kept over the changes of the world
//! ([ADR-0365](../../../../docs/adr/ADR-0365-plugins-show-fake-blocks.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{ChunkChange, Fake, FakeSign, SignSide};
use crate::protocol::generated::play::clientbound::{BlockDestruction, BlockEntityData};
use crate::protocol::{Nbt, NbtCompound, NbtList, Position, VarInt, marker};
use orewyn_shared::world::{BlockRegistry, ChunkPos};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::block_view;
use crate::edge::states::world::{component, setup};

type Pos = [i32; 3];

/// The fake blocks of a client by chunk, which the kernel bounds.
#[derive(Debug, Default)]
pub(crate) struct Fakes {
    chunks: BTreeMap<ChunkPos, BTreeMap<Pos, Fake>>,
    /// Signs that the client may have removed on its own. It takes their text
    /// only once the change that it predicted is acknowledged.
    resign: BTreeSet<Pos>,
}

fn chunk_of([x, _, z]: Pos) -> ChunkPos {
    ChunkPos::of_block(x, z)
}

fn side(side: &SignSide) -> Result<Nbt, EdgeError> {
    let lines = side
        .lines
        .iter()
        .map(|l| component(l).map(|c| c.as_nbt().clone()));
    let messages = NbtList::new(lines.collect::<Result<_, _>>()?).map_err(|e| setup(&e))?;
    Ok(Nbt::Compound(
        NbtCompound::default()
            .with("messages", Nbt::List(messages))
            .with("color", Nbt::String(side.color.clone()))
            .with("has_glowing_text", Nbt::Byte(i8::from(side.glowing))),
    ))
}

fn sign_packet(
    [x, y, z]: Pos,
    sign: &FakeSign,
    reg: &BlockRegistry,
) -> Result<Option<BlockEntityData>, EdgeError> {
    let kind = if sign.hanging {
        "minecraft:hanging_sign"
    } else {
        "minecraft:sign"
    };
    let Some(kind) = reg.block_entity_type(kind) else {
        return Ok(None);
    };
    let [front, back] = &sign.sides;
    Ok(Some(BlockEntityData {
        pos: Position::new(x, y, z).map_err(|e| setup(&e))?,
        block_entity_type: VarInt(kind),
        data: NbtCompound::default()
            .with("front_text", side(front)?)
            .with("back_text", side(back)?),
    }))
}

impl Fakes {
    /// Forgets all, for a world change.
    pub(crate) fn clear(&mut self) {
        self.chunks.clear();
        self.resign.clear();
    }

    /// The kernel corrects these positions, where the client predicted a change.
    pub(crate) fn predicted(&mut self, blocks: &[(Pos, u32)]) {
        let signs = blocks.iter().map(|(p, _)| *p).filter(|p| {
            let chunk = self.chunks.get(&chunk_of(*p));
            chunk
                .and_then(|c| c.get(p))
                .is_some_and(|f| f.sign.is_some())
        });
        let signs: Vec<Pos> = signs.collect();
        self.resign.extend(signs);
    }

    /// The signs to show again, now that the predictions are undone.
    pub(crate) fn take_resign(&mut self) -> Vec<(Pos, Fake)> {
        std::mem::take(&mut self.resign)
            .into_iter()
            .filter_map(|p| Some((p, self.chunks.get(&chunk_of(p))?.get(&p)?.clone())))
            .collect()
    }

    /// Whether the client shows something else at this position.
    pub(crate) fn hides(&self, pos: Pos) -> bool {
        self.chunks
            .get(&chunk_of(pos))
            .is_some_and(|c| c.contains_key(&pos))
    }

    /// Takes these positions out; the kernel sends what is there next.
    pub(crate) fn remove(&mut self, positions: &[Pos]) {
        for &pos in positions {
            if let Some(chunk) = self.chunks.get_mut(&chunk_of(pos)) {
                chunk.remove(&pos);
                if chunk.is_empty() {
                    self.chunks.remove(&chunk_of(pos));
                }
            }
        }
    }

    /// Keeps these fakes, and returns those of the chunks that `held` says the client has.
    pub(crate) fn insert(
        &mut self,
        shown: Vec<(Pos, Fake)>,
        held: impl Fn(ChunkPos) -> bool,
    ) -> Vec<(Pos, Fake)> {
        let mut now = Vec::new();
        for (pos, fake) in shown {
            let at = chunk_of(pos);
            if held(at) {
                now.push((pos, fake.clone()));
            }
            self.chunks.entry(at).or_default().insert(pos, fake);
        }
        now
    }

    /// The fakes of a chunk that was just sent.
    pub(crate) fn in_chunk(&self, at: ChunkPos) -> Vec<(Pos, Fake)> {
        self.chunks
            .get(&at)
            .map(|c| c.iter().map(|(p, f)| (*p, f.clone())).collect())
            .unwrap_or_default()
    }

    /// The changes of the world that the client may be told of: those at no fake position.
    pub(crate) fn unhidden(&self, blocks: &[(Pos, u32)]) -> Vec<(Pos, u32)> {
        blocks
            .iter()
            .filter(|(p, _)| !self.hides(*p))
            .copied()
            .collect()
    }

    /// A change of a chunk without what it says about fake positions.
    pub(crate) fn filter(&self, change: &ChunkChange) -> ChunkChange {
        let mut out = change.clone();
        out.blocks = self.unhidden(&change.blocks);
        out.entities.retain(|p| !self.hides(*p));
        out
    }

    /// Whether any fake is in the chunk.
    pub(crate) fn touches(&self, at: ChunkPos) -> bool {
        self.chunks.contains_key(&at)
    }
}

/// Shows fakes: the blocks, then the text of the signs.
pub(crate) async fn show(
    io: &mut Io<marker::Play>,
    reg: Option<&BlockRegistry>,
    fakes: &[(Pos, Fake)],
) -> Result<(), EdgeError> {
    let blocks: Vec<_> = fakes.iter().map(|(p, f)| (*p, f.state)).collect();
    block_view::blocks(io, &blocks).await?;
    let Some(reg) = reg else {
        return Ok(());
    };
    for (pos, fake) in fakes {
        if let Some(sign) = &fake.sign
            && let Some(packet) = sign_packet(*pos, sign, reg)?
        {
            io.send(&packet).await?;
        }
    }
    Ok(())
}

/// Shows or takes away one crack of digging.
pub(crate) async fn crack(
    io: &mut Io<marker::Play>,
    id: i32,
    [x, y, z]: Pos,
    stage: u8,
) -> Result<(), EdgeError> {
    let pos = Position::new(x, y, z).map_err(|e| setup(&e))?;
    let progress = stage;
    let id = VarInt(id);
    io.send(&BlockDestruction { id, pos, progress }).await
}
