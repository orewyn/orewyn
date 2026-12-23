//! `example:lobby-island`, the world generator of the lobby: a floating steampunk island. The island's rock is
//! computed column by column; everything built on it is a [`Model`] made once with `loam::kit`
//! and copied into chunks.

mod airship;
mod billboard;
mod brush;
mod connect;
mod gardens;
mod gears;
mod house;
mod model;
mod plaza;
mod terrain;
mod tower;
mod works;

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use loam::chunks::codec::{decode_chunk, encode_chunk, encode_spawn};
use loam::chunks::{Chunk, HeightmapKind, Status, StatusPlan};
use loam::world::host::blocks::read;
use loam::world::host::types::handles::WorldHandle;

use self::model::Model;
// `provides` implements the contract for the exports type that `loam::export!` declares.
use crate::__LoamExports;

/// The generator. It keeps the block state ID of each name that it has asked for.
#[loam::plugin(id = "example:lobby-island")]
#[derive(Default)]
pub struct Island {
    ids: BTreeMap<String, u32>,
}

type Builder = fn(&mut Model) -> Result<(), String>;

/// Each builder with the columns that it draws in, as `[[west, east], [north, south]]`, so
/// that a chunk runs only the builders that can reach it.
const BUILDERS: [([[i32; 2]; 2], Builder); 8] = [
    ([[-48, 48], [-48, 48]], terrain::build),
    ([[-36, 36], [-36, 36]], plaza::build),
    ([[-27, 31], [-30, 30]], gardens::build),
    ([[-7, 7], [-29, -15]], tower::build),
    ([[-29, 28], [6, 23]], works::build),
    ([[8, 31], [-26, -9]], gears::build),
    ([[-70, -28], [-11, 11]], airship::build),
    ([[-31, 31], [44, 49]], billboard::build),
];

fn model_of(cx: i32, cz: i32) -> Result<Model, String> {
    let mut model = Model::of_chunk(cx, cz);
    for ([x, z], build) in BUILDERS {
        if !model.xs(x[0], x[1]).is_empty() && !model.zs(z[0], z[1]).is_empty() {
            build(&mut model)?;
        }
    }
    connect::join(&mut model);
    Ok(model)
}

#[loam::handlers(id = "example:lobby-island")]
impl Island {}

impl Island {
    fn id(&mut self, name: &str) -> Result<u32, String> {
        if let Some(id) = self.ids.get(name) {
            return Ok(*id);
        }
        let id = read::state_id(name)?;
        self.ids.insert(name.to_string(), id);
        Ok(id)
    }

    /// Writes the blocks of one chunk, and returns the height of each column (blocks above
    /// the bottom of the world, plus one).
    fn fill(&mut self, chunk: &mut Chunk) -> Result<[u16; 256], String> {
        let model = model_of(chunk.pos.x, chunk.pos.z)?;
        let bottom = chunk.dimension.min_y;
        let mut heights = [0_u16; 256];
        for (p, name) in model.chunk() {
            let id = self.id(name)?;
            chunk.set_block(p.x, p.y, p.z, id);
            let column = usize::try_from((p.z & 15) * 16 + (p.x & 15)).unwrap_or(0);
            let height = u16::try_from(p.y - bottom + 1).unwrap_or(0);
            if let Some(h) = heights.get_mut(column) {
                *h = (*h).max(height);
            }
        }
        Ok(heights)
    }
}

#[loam::provides("loam:world-gen/api@0.1")]
impl Island {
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
