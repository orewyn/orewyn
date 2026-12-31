use crate::model::world_storage::{WorldMeta, WorldStorage};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::model::lighting::Lighting;
use crate::model::saving::Saving;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::{NeighbourRef, OldChunks, WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BlockPos, Chunk, ChunkLight, ChunkPos, DimensionType, LightSection, SectionLight, Status,
    StatusPlan, Step,
};

/// A generator that writes the status number into one block of its chunk, and in `features`
/// reads that every neighbour has reached `surface`.
pub struct Test {
    pub calls: AtomicUsize,
}

fn step(status: Status, radius: u8, needs: Status) -> Step {
    Step {
        status,
        radius,
        needs,
        writes: false,
    }
}

impl WorldGenerator for Test {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::new(vec![
            step(Status::Noise, 0, Status::Empty),
            step(Status::Surface, 1, Status::Noise),
            step(Status::Features, 1, Status::Surface),
        ])
        .unwrap_or_else(|_| StatusPlan::single(Status::Features))
    }

    fn generate(
        &self,
        _: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let needs = match status {
            Status::Surface => Status::Noise,
            Status::Features => Status::Surface,
            _ => Status::Empty,
        };
        if neighbours.iter().any(|n| n.chunk.status < needs) {
            return Err("a neighbour is below the status that the step needs".to_owned());
        }
        let (x, z) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let _ = chunk.set_block(x, -64 + i32::from(status as u8), z, 1 + status as u32);
        // A biome that is written over stays in the palette, as the fill value of a real
        // generator does.
        let _ = chunk.set_biome(x, -64, z, 5);
        let _ = chunk.set_biome(x, -64, z, 0);
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        None
    }
}

#[derive(Default)]
pub struct Memory {
    pub chunks: Mutex<BTreeMap<ChunkPos, Chunk>>,
    pub saves: AtomicUsize,
    pub fail_saves: AtomicUsize,
    /// Locked by a test, it keeps every save waiting.
    pub gate: Mutex<()>,
    /// Held by a test to keep every load waiting.
    pub reads: Mutex<()>,
    /// Stands in for a format that keeps a world in one file.
    pub whole: AtomicBool,
    /// Writes of the file of a whole world.
    pub commits: AtomicUsize,
    unwritten: AtomicBool,
}

impl OldChunks for Memory {}

impl WorldStorage for Memory {
    fn open(&self, _: &str, _: &str, _: &DimensionType) -> Result<WorldMeta, String> {
        Ok(WorldMeta::default())
    }
    fn open_read_only(
        &self,
        world: &str,
        path: &str,
        dimension: &DimensionType,
    ) -> Result<WorldMeta, String> {
        self.open(world, path, dimension)
    }
    fn chunks(&self, _: &str) -> Result<Vec<ChunkPos>, String> {
        let all = self.chunks.lock().map_err(|e| e.to_string())?;
        Ok(all.keys().copied().collect())
    }
    fn load(&self, _: &str, positions: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        let _open = self.reads.lock().map_err(|e| e.to_string())?;
        let all = self.chunks.lock().map_err(|e| e.to_string())?;
        Ok(positions.iter().map(|p| all.get(p).cloned()).collect())
    }
    fn save(&self, _: &str, chunks: &[Chunk]) -> Result<(), String> {
        let _open = self.gate.lock().map_err(|e| e.to_string())?;
        if self.fail_saves.load(Ordering::Relaxed) > 0 {
            self.fail_saves.fetch_sub(1, Ordering::Relaxed);
            return Err("disk full".to_owned());
        }
        self.saves.fetch_add(1, Ordering::Relaxed);
        let mut all = self.chunks.lock().map_err(|e| e.to_string())?;
        for c in chunks {
            all.insert(c.pos, c.clone());
        }
        Ok(())
    }
    fn saves_whole(&self) -> bool {
        self.whole.load(Ordering::Relaxed)
    }
    fn keep(&self, world: &str, chunks: &[Saving]) -> Result<(), String> {
        if !self.saves_whole() {
            return self.save_shared(world, chunks);
        }
        let mut all = self.chunks.lock().map_err(|e| e.to_string())?;
        all.extend(chunks.iter().map(|c| (c.chunk.pos, c.whole())));
        self.unwritten.store(true, Ordering::Relaxed);
        Ok(())
    }
    fn commit(&self, _: &str) -> Result<(), String> {
        let _open = self.gate.lock().map_err(|e| e.to_string())?;
        if !self.unwritten.load(Ordering::Relaxed) {
            return Ok(());
        }
        if self.fail_saves.load(Ordering::Relaxed) > 0 {
            self.fail_saves.fetch_sub(1, Ordering::Relaxed);
            return Err("disk full".to_owned());
        }
        self.unwritten.store(false, Ordering::Relaxed);
        self.commits.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
    fn close(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

pub struct Dark;

impl Lighting for Dark {
    fn light(&self, _: &WorldCtx, c: &Chunk, n: &[NeighbourRef<'_>]) -> Result<ChunkLight, String> {
        let mut light = ChunkLight::unlit(c.sections.len());
        let level = u8::try_from(n.len()).unwrap_or(0);
        light
            .sky
            .iter_mut()
            .for_each(|s| *s = SectionLight::Uniform(level));
        light
            .block
            .iter_mut()
            .for_each(|s| *s = SectionLight::Uniform(0));
        Ok(light)
    }

    fn update(&self, _: &[&Chunk], _: &[Pos]) -> Vec<LightSection> {
        Vec::new()
    }
}
