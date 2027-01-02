//! Reading one chunk of a world that may hold older chunks.

use std::collections::BTreeMap;

use crate::model::world_upgrade::UPGRADE_CHUNK;
use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::{Chunk, ChunkPos, HeightmapKind, Status};

use super::{Backup, Upgrade, data_version, zoom};
use crate::convert::{ChunkCodec, needs_biomes};
use crate::dimensions::SaveWorlds;
use crate::error::AnvilError;
use crate::sidecar::Sidecars;
use crate::world::{Regions, WorldFolder};

/// What a load needs of an open world.
pub(crate) struct Source<'a> {
    pub codec: &'a ChunkCodec,
    pub upgrade: Option<&'a Upgrade>,
    pub folder: &'a WorldFolder,
    pub regions: &'a Regions,
    pub sidecars: &'a Sidecars,
    pub seed: Option<i64>,
    /// The worlds of the save, which the compasses of a chunk name by dimension.
    pub worlds: SaveWorlds,
}

impl Source<'_> {
    /// The chunk at `pos`, or `None` if it is not stored. An older chunk is upgraded,
    /// after its region file went to the backup.
    pub(crate) fn load(&self, pos: ChunkPos) -> Result<Option<Chunk>, AnvilError> {
        let Some(mut nbt) = self.current(pos, true)? else {
            return Ok(None);
        };
        let upgrade = self.upgrade.map(|u| (u, self.folder.root()));
        self.sidecars
            .join(pos, self.codec.data_version, &mut nbt, upgrade)?;
        self.worlds.to_worlds(&mut nbt);
        let rebuild = needs_biomes(&nbt);
        let mut chunk = self.codec.decode(&nbt)?;
        if rebuild && let Some(seed) = self.seed {
            let around = self.neighbours(pos, &chunk)?;
            zoom::zoom(&mut chunk, &around, seed, &self.codec.registries.biomes);
        }
        finish(&mut chunk, self.codec);
        Ok(Some(chunk))
    }

    /// The `blending_data` of the chunk at `pos`, which only a chunk of an older version
    /// has.
    pub(crate) fn blending_data(&self, pos: ChunkPos) -> Result<Option<NbtCompound>, AnvilError> {
        let nbt = self.current(pos, false)?;
        Ok(nbt.and_then(|n| n.get("blending_data").and_then(Nbt::as_compound).cloned()))
    }

    /// The NBT at `pos` in the current format.
    fn current(&self, pos: ChunkPos, keep: bool) -> Result<Option<NbtCompound>, AnvilError> {
        let Some(nbt) = self.regions.read_nbt(pos.x, pos.z)? else {
            return Ok(None);
        };
        let older = data_version(&nbt).filter(|v| *v < self.codec.data_version);
        let (Some(from), Some(upgrade)) = (older, self.upgrade) else {
            return Ok(Some(nbt));
        };
        if keep {
            let backup = Backup::new(self.folder.root(), from);
            self.regions.keep(pos.x, pos.z, &backup)?;
        }
        let what = format!("chunk ({}, {})", pos.x, pos.z);
        let new = upgrade.apply(&what, UPGRADE_CHUNK, from, &nbt)?;
        Ok(Some(new))
    }

    /// The chunk and its stored neighbours, for their biomes. A neighbour that cannot be
    /// read is left out: it reports its own error when it loads.
    fn neighbours(
        &self,
        pos: ChunkPos,
        centre: &Chunk,
    ) -> Result<BTreeMap<ChunkPos, Chunk>, AnvilError> {
        let mut out = BTreeMap::from([(pos, centre.clone())]);
        for (dx, dz) in (-1..=1).flat_map(|z| (-1..=1).map(move |x| (x, z))) {
            let at = ChunkPos {
                x: pos.x + dx,
                z: pos.z + dz,
            };
            if at == pos {
                continue;
            }
            // ponytail: each neighbour is upgraded again. Upgrade path: a cache of the
            // noise biomes of recent chunks.
            if let Some(nbt) = self.current(at, false)?
                && let Ok(chunk) = self.codec.decode(&nbt)
            {
                out.insert(at, chunk);
            }
        }
        Ok(out)
    }
}

/// What the vanilla server makes again when it loads a chunk that lacks it, as an upgraded
/// chunk does: the heightmaps, and the light, which the kernel makes for a chunk below `full`.
fn finish(chunk: &mut Chunk, codec: &ChunkCodec) {
    if chunk.status >= Status::Features
        && chunk
            .heightmaps
            .get(HeightmapKind::WorldSurface, 0, 0)
            .is_none()
    {
        chunk.prime_heightmaps(&codec.registries.blocks);
    }
    // `light`, not `features`: the chunk was generated long ago, and gets no new animals.
    if chunk.status > Status::Light && !chunk.light.is_lit() {
        chunk.status = Status::Light;
    }
}
