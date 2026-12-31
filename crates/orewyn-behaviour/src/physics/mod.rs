//! `vanilla:physics`: the collision of a box with the blocks, and the
//! movement of players and other living entities through them, as vanilla does them
//! ([ADR-0149](../../../docs/adr/ADR-0149-collision-shapes-and-vanilla-physics.md),
//! [ADR-0214](../../../docs/adr/ADR-0214-player-movement-in-vanilla-physics.md)).

mod block;
mod collide;
mod player;
mod provider;
mod ray;

use std::collections::BTreeMap;

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::physics::Aabb;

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

/// `reports/collision.json`: the shapes of the block states and what differs from a full
/// block, as the report has them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CollisionReport {
    shapes: Vec<Vec<[f64; 6]>>,
    states: Vec<usize>,
    /// The outline shape of each state, in `shapes`; reports written by hand may leave it out.
    #[serde(default)]
    outlines: Vec<usize>,
    /// Friction, speed, jump and bounce of the blocks that differ.
    factors: BTreeMap<String, [f32; 4]>,
}

/// The collision shapes of every block state.
#[derive(Debug)]
pub struct VanillaPhysics {
    shapes: Shapes,
    /// What the crosshair meets.
    outlines: Shapes,
    traits: Vec<block::Traits>,
}

impl CollisionReport {
    /// Reads `reports/collision.json`.
    ///
    /// # Errors
    ///
    /// The report is malformed.
    pub fn from_json(json: &str) -> Result<Self, PhysicsError> {
        Ok(serde_json::from_str(json)?)
    }

    /// The boxes of each block state at the origin of its block, those of its collision shape
    /// and those of its outline shape.
    ///
    /// # Errors
    ///
    /// A state names a shape that the report does not have.
    pub fn shapes(self) -> Result<(Shapes, Shapes), PhysicsError> {
        let mut collided = self.states.iter().enumerate();
        let mut drawn = self.outlines.iter().enumerate();
        let missing = |(_, s): &(usize, &usize)| **s >= self.shapes.len();
        if let Some((state, _)) = collided.find(missing).or_else(|| drawn.find(missing)) {
            return Err(PhysicsError::NoShape(state));
        }
        let shapes: Vec<Vec<Aabb>> = self
            .shapes
            .iter()
            .map(|boxes| {
                boxes
                    .iter()
                    .map(|&[x0, y0, z0, x1, y1, z1]| Aabb {
                        min: [x0, y0, z0].into(),
                        max: [x1, y1, z1].into(),
                    })
                    .collect()
            })
            .collect();
        let outlines = Shapes {
            shapes: shapes.clone(),
            states: self.outlines,
        };
        let collision = Shapes {
            shapes,
            states: self.states,
        };
        Ok((collision, outlines))
    }
}

/// The boxes of one kind of shape of the block states, deduplicated as the report has them.
#[derive(Debug)]
pub struct Shapes {
    shapes: Vec<Vec<Aabb>>,
    states: Vec<usize>,
}

impl Shapes {
    /// The boxes of a state, at the origin of its block; none for an unknown state.
    pub fn of(&self, state: u32) -> &[Aabb] {
        usize::try_from(state)
            .ok()
            .and_then(|s| self.states.get(s))
            .and_then(|s| self.shapes.get(*s))
            .map_or(&[], Vec::as_slice)
    }
}

impl VanillaPhysics {
    /// Reads `reports/collision.json`. `blocks` says which states hold water.
    ///
    /// # Errors
    ///
    /// The report is malformed.
    pub fn from_report(json: &str, blocks: &BlockRegistry) -> Result<Self, PhysicsError> {
        Self::from_table(CollisionReport::from_json(json)?, blocks)
    }

    /// Like [`from_report`](Self::from_report), from a report that was read before.
    ///
    /// # Errors
    ///
    /// A state names a shape that the report does not have.
    pub fn from_table(
        report: CollisionReport,
        blocks: &BlockRegistry,
    ) -> Result<Self, PhysicsError> {
        let traits = (0..report.states.len())
            .map(|id| {
                u32::try_from(id).map_or_else(
                    |_| block::Traits::default(),
                    |id| block::Traits::of(blocks, id, &report.factors),
                )
            })
            .collect();
        let (shapes, outlines) = report.shapes()?;
        Ok(Self {
            shapes,
            outlines,
            traits,
        })
    }

    /// The boxes of a state, at the origin of its block.
    fn shape(&self, state: u32) -> &[Aabb] {
        self.shapes.of(state)
    }
}
