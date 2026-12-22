//! `example:skyport`: the world generator of the example lobby, a floating steampunk island.
//! The island's rock is computed column by column;
//! everything built on it is a [`Model`] made once with `loam::kit` and copied into chunks.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod airship;
pub mod layout;
mod machines;
mod model;
mod plaza;
mod terrain;
mod tower;

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use loam::chunks::codec::{decode_chunk, encode_chunk, encode_spawn};
use loam::chunks::{Chunk, HeightmapKind, Status, StatusPlan};
use loam::world::host::blocks::read;
use loam::world::host::types::handles::WorldHandle;

use self::model::Model;

/// The generator. It keeps the model and the block state IDs it has asked for.
#[loam::plugin]
#[derive(Default)]
pub struct Skyport {
    model: Option<Model>,
    ids: BTreeMap<&'static str, u32>,
}

#[loam::handlers]
impl Skyport {}

fn build_model() -> Result<Model, String> {
    let mut model = Model::default();
    plaza::build(&mut model)?;
    tower::build(&mut model)?;
    machines::build(&mut model)?;
    airship::build(&mut model)?;
    Ok(model)
}

impl Skyport {
    fn id(&mut self, name: &'static str) -> Result<u32, String> {
        if let Some(id) = self.ids.get(name) {
            return Ok(*id);
        }
        let id = read::state_id(name)?;
        self.ids.insert(name, id);
        Ok(id)
    }

    /// Writes the rock and then the buildings of one chunk, and returns the height of each
    /// column (blocks above the bottom of the world, plus one).
    fn fill(&mut self, chunk: &mut Chunk) -> Result<[u16; 256], String> {
        let model = match self.model.take() {
            Some(m) => m,
            None => build_model()?,
        };
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let bottom = chunk.dimension.min_y;
        let mut heights = [0_u16; 256];
        let mut blocks = Vec::new();
        for z in z0..z0 + 16 {
            for x in x0..x0 + 16 {
                terrain::column(x, z, |y, name| blocks.push((x, y, z, name)));
            }
        }
        blocks.extend(model.chunk(chunk.pos.x, chunk.pos.z));
        self.model = Some(model);
        for (x, y, z, name) in blocks {
            let id = self.id(name)?;
            chunk.set_block(x, y, z, id);
            let column = usize::try_from((z - z0) * 16 + (x - x0)).unwrap_or(0);
            let height = u16::try_from(y - bottom + 1).unwrap_or(0);
            if let Some(h) = heights.get_mut(column) {
                *h = (*h).max(height);
            }
        }
        Ok(heights)
    }
}

#[loam::provides("loam:world-gen/api@0.1")]
impl Skyport {
    fn statuses(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
        Ok(StatusPlan::single(Status::Features).encode())
    }

    fn generate(
        &mut self,
        _world: WorldHandle,
        _seed: i64,
        chunk: Vec<u8>,
        status: u8,
        _neighbours: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let status = Status::from_u8(status).ok_or("unknown status")?;
        let mut chunk = decode_chunk(&chunk).map_err(|e| e.to_string())?;
        let heights = self.fill(&mut chunk)?;
        for kind in [
            HeightmapKind::WorldSurface,
            HeightmapKind::OceanFloor,
            HeightmapKind::MotionBlocking,
            HeightmapKind::MotionBlockingNoLeaves,
        ] {
            chunk.heightmaps.set_map(kind, heights);
        }
        chunk.status = status;
        Ok(encode_chunk(&chunk))
    }

    fn dimension_types(&mut self, _world: WorldHandle) -> Result<String, String> {
        Ok("minecraft:overworld".to_string())
    }

    fn spawn(&mut self, _world: WorldHandle, _seed: i64) -> Result<Vec<u8>, String> {
        Ok(encode_spawn(Some((0, crate::layout::DECK + 1, 0))))
    }
}
