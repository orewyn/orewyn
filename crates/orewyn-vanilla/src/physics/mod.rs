//! `vanilla:physics`: the collision of a box with the blocks, as vanilla
//! does it ([ADR 0198](../../../docs/adr/0198-collision-shapes-and-vanilla-physics.md)).

mod collide;

use orewyn_world::BlockRegistry;
use orewyn_world::physics::{Aabb, BlockReader, Physics};

/// Why the collision report could not be read.
#[derive(Debug, thiserror::Error)]
pub enum PhysicsError {
    /// The report is not the JSON that the extractor writes.
    #[error("the collision report is malformed: {0}")]
    Json(#[from] serde_json::Error),
    /// A state names a shape that the report does not have.
    #[error("block state {0} names a shape that the collision report does not have")]
    NoShape(usize),
}

#[derive(serde::Deserialize)]
struct Report {
    shapes: Vec<Vec<[f64; 6]>>,
    states: Vec<usize>,
}

/// The collision shapes of every block state.
#[derive(Debug)]
pub struct VanillaPhysics {
    shapes: Shapes,
    water: Vec<bool>,
}

/// Reads `reports/collision.json`: the boxes of each block state at the origin of its block.
pub(crate) fn state_shapes(json: &str) -> Result<Shapes, PhysicsError> {
    let report: Report = serde_json::from_str(json)?;
    if let Some(state) = report.states.iter().position(|s| *s >= report.shapes.len()) {
        return Err(PhysicsError::NoShape(state));
    }
    let shapes = report
        .shapes
        .iter()
        .map(|boxes| {
            boxes
                .iter()
                .map(|&[x0, y0, z0, x1, y1, z1]| Aabb {
                    min: [x0, y0, z0],
                    max: [x1, y1, z1],
                })
                .collect()
        })
        .collect();
    Ok(Shapes {
        shapes,
        states: report.states,
    })
}

/// The collision boxes of the block states, deduplicated as the report has them.
#[derive(Debug)]
pub(crate) struct Shapes {
    shapes: Vec<Vec<Aabb>>,
    states: Vec<usize>,
}

impl Shapes {
    /// The boxes of a state, at the origin of its block; none for an unknown state.
    pub(crate) fn of(&self, state: u32) -> &[Aabb] {
        usize::try_from(state)
            .ok()
            .and_then(|s| self.states.get(s))
            .and_then(|s| self.shapes.get(*s))
            .map_or(&[], Vec::as_slice)
    }

    /// The number of states.
    pub(crate) fn len(&self) -> usize {
        self.states.len()
    }
}

impl VanillaPhysics {
    /// Reads `reports/collision.json`. `blocks` says which states hold water.
    ///
    /// # Errors
    ///
    /// The report is malformed.
    pub fn from_report(json: &str, blocks: &BlockRegistry) -> Result<Self, PhysicsError> {
        let shapes = state_shapes(json)?;
        let water = (0..shapes.len())
            .map(|id| u32::try_from(id).is_ok_and(|id| holds_water(blocks, id)))
            .collect();
        Ok(Self { shapes, water })
    }

    /// The boxes of a state, at the origin of its block.
    fn shape(&self, state: u32) -> &[Aabb] {
        self.shapes.of(state)
    }
}

fn holds_water(blocks: &BlockRegistry, id: u32) -> bool {
    matches!(
        blocks.block_name(id),
        Some("minecraft:water" | "minecraft:bubble_column")
    ) || blocks
        .state(id)
        .is_some_and(|s| s.pairs().any(|pair| pair == ("waterlogged", "true")))
}

impl Physics for VanillaPhysics {
    fn collide(
        &self,
        blocks: &dyn BlockReader,
        body: Aabb,
        motion: [f64; 3],
        step: f64,
        on_ground: bool,
    ) -> [f64; 3] {
        self.walk(blocks, body, motion, step, on_ground)
    }

    fn is_free(&self, blocks: &dyn BlockReader, body: Aabb) -> bool {
        let body = body.shrunk(collide::EPSILON);
        self.around(blocks, body)
            .iter()
            .all(|block| !block.iter().any(|b| b.intersects(&body)))
    }

    fn enters(&self, blocks: &dyn BlockReader, from: Aabb, to: Aabb) -> bool {
        // As vanilla: per block, with both boxes shrunk by 1e-5.
        let (from, to) = (from.shrunk(1.0e-5), to.shrunk(1.0e-5));
        self.around(blocks, to).iter().any(|block| {
            block.iter().any(|b| b.intersects(&to)) && !block.iter().any(|b| b.intersects(&from))
        })
    }

    fn is_water(&self, state: u32) -> bool {
        usize::try_from(state)
            .ok()
            .and_then(|s| self.water.get(s))
            .is_some_and(|w| *w)
    }
}
