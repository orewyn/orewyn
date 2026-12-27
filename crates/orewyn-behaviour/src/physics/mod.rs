//! `vanilla:physics`: the collision of a box with the blocks, and the
//! movement of players and other living entities through them, as vanilla does them
//! ([ADR-0149](../../../docs/adr/ADR-0149-collision-shapes-and-vanilla-physics.md),
//! [ADR-0214](../../../docs/adr/ADR-0214-player-movement-in-vanilla-physics.md)).

mod block;
mod collide;
mod player;
mod ray;

use self::collide::Who;

use std::collections::BTreeMap;

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::physics::{Aabb, BlockReader, Drive, Keys, Mover, Physics};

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

/// Reads `reports/collision.json`: the boxes of each block state at the origin of its block,
/// those of its collision shape and those of its outline shape.
///
/// # Errors
///
/// The report is malformed.
pub fn state_shapes(json: &str) -> Result<(Shapes, Shapes), PhysicsError> {
    shapes_of(serde_json::from_str(json)?)
}

fn shapes_of(report: Report) -> Result<(Shapes, Shapes), PhysicsError> {
    let mut collided = report.states.iter().enumerate();
    let mut drawn = report.outlines.iter().enumerate();
    let missing = |(_, s): &(usize, &usize)| **s >= report.shapes.len();
    if let Some((state, _)) = collided.find(missing).or_else(|| drawn.find(missing)) {
        return Err(PhysicsError::NoShape(state));
    }
    let shapes: Vec<Vec<Aabb>> = report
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
    let outlines = Shapes {
        shapes: shapes.clone(),
        states: report.outlines,
    };
    let collision = Shapes {
        shapes,
        states: report.states,
    };
    Ok((collision, outlines))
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
        let report: Report = serde_json::from_str(json)?;
        let traits = (0..report.states.len())
            .map(|id| {
                u32::try_from(id).map_or_else(
                    |_| block::Traits::default(),
                    |id| block::Traits::of(blocks, id, &report.factors),
                )
            })
            .collect();
        let (shapes, outlines) = shapes_of(report)?;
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

/// A box of which only its place is known: it stands on the scaffolding
/// below its feet.
fn standing(body: Aabb) -> Who {
    Who {
        bottom: body.min[1],
        descending: false,
        fall: 0.0,
    }
}

/// Whether a box may be where it is: nobody knows here that it sneaks its way
/// down through scaffolding, so it may.
fn sinking(body: Aabb) -> Who {
    Who {
        descending: true,
        ..standing(body)
    }
}

impl Physics for VanillaPhysics {
    fn boxes(&self, state: u32) -> &[Aabb] {
        self.shapes.of(state)
    }

    fn collide(
        &self,
        blocks: &dyn BlockReader,
        body: Aabb,
        motion: [f64; 3],
        step: f64,
        on_ground: bool,
    ) -> [f64; 3] {
        #[expect(clippy::cast_possible_truncation, reason = "a step height")]
        let step = step as f32;
        self.walk(
            blocks,
            body,
            motion,
            step,
            (on_ground, Some(standing(body))),
        )
    }

    fn is_free(&self, blocks: &dyn BlockReader, body: Aabb) -> bool {
        let body = body.shrunk(collide::EPSILON);
        self.no_collision(blocks, body, Some(sinking(body)))
    }

    fn enters(&self, blocks: &dyn BlockReader, from: Aabb, to: Aabb) -> bool {
        // As vanilla: per block, with both boxes shrunk by 1e-5, and the shapes
        // as the feet find them before the move.
        let who = Some(sinking(from));
        let (from, to) = (from.shrunk(1.0e-5), to.shrunk(1.0e-5));
        let mut entered = false;
        self.around(blocks, to, who, |_, shape, origin| {
            let meets = |area| shape.iter().any(|b| b.moved(origin).intersects(area));
            entered = entered || (meets(&to) && !meets(&from));
        });
        entered
    }

    fn tick(&self, blocks: &dyn BlockReader, body: &mut Mover, keys: Keys) {
        self.player_tick(blocks, body, keys);
    }

    fn live(&self, blocks: &dyn BlockReader, body: &mut Mover, drive: Drive) {
        self.living_tick(blocks, body, drive);
    }

    fn water_height(&self, blocks: &dyn BlockReader, [x, y, z]: [i32; 3]) -> Option<(f64, bool)> {
        let water = |at_y| {
            let fluid = self.traits_of(blocks.block(x, at_y, z)).fluid;
            fluid.filter(|f| !f.lava)
        };
        let fluid = water(y)?;
        let height = if water(y.saturating_add(1)).is_some() {
            1.0
        } else {
            f64::from(f32::from(fluid.amount) / 9.0)
        };
        Some((height, fluid.amount == 8 && !fluid.falling))
    }

    fn is_water(&self, state: u32) -> bool {
        self.traits_of(Some(state)).fluid.is_some_and(|f| !f.lava)
    }

    fn is_lava(&self, state: u32) -> bool {
        self.traits_of(Some(state)).fluid.is_some_and(|f| f.lava)
    }

    fn climbable(&self, state: u32) -> bool {
        self.traits_of(Some(state)).climbable
    }

    fn clip(&self, blocks: &dyn BlockReader, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
        self.first_hit(blocks, from, to)
    }

    fn trace(
        &self,
        blocks: &dyn BlockReader,
        from: [f64; 3],
        to: [f64; 3],
        what: &orewyn_shared::world::rays::Blocks,
    ) -> Option<orewyn_shared::world::rays::BlockHit> {
        self.traced(blocks, from, to, what)
    }

    fn wet(&self, blocks: &dyn BlockReader, body: Aabb) -> bool {
        self.water_reaches(blocks, body)
    }
}
