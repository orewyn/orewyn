//! Chunk statuses and the plan that a generator gives for them.

use crate::world::error::WorldError;
use crate::world::prelude::*;

/// How far a chunk has come. The names are those of the config and the contracts. Chunk NBT has
/// vanilla's names, which `orewyn::storage::anvil` maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Status {
    /// Nothing is generated.
    Empty = 0,
    /// Biomes are set.
    Biomes = 1,
    /// Base terrain: stone, water and aquifers.
    Noise = 2,
    /// Surface blocks.
    Surface = 3,
    /// Caves and canyons.
    Carvers = 4,
    /// Features: trees, ores, vegetation.
    Features = 5,
    /// Light is calculated.
    Light = 6,
    /// Ready to send and to play in.
    Full = 7,
}

impl Status {
    /// Every status, lowest first.
    pub const ALL: [Self; 8] = [
        Self::Empty,
        Self::Biomes,
        Self::Noise,
        Self::Surface,
        Self::Carvers,
        Self::Features,
        Self::Light,
        Self::Full,
    ];

    /// The name, as in config.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Biomes => "biomes",
            Self::Noise => "noise",
            Self::Surface => "surface",
            Self::Carvers => "carvers",
            Self::Features => "features",
            Self::Light => "light",
            Self::Full => "full",
        }
    }

    /// The status with this name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }

    /// The status with this number.
    #[must_use]
    pub fn from_u8(n: u8) -> Option<Self> {
        Self::ALL.get(usize::from(n)).copied()
    }
}

/// The bit of an encoded radius that marks a step that writes its neighbours.
const WRITES: u8 = 0x80;

/// One step of generation. To reach `status`, the step needs the chunks within `radius` (a square:
/// 1 means 3 by 3) to be at `needs` or higher. The chunk itself must be at the status before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// The status that the step produces.
    pub status: Status,
    /// How many chunks around the chunk the step reads, in each direction.
    pub radius: u8,
    /// The status that those neighbours must have.
    pub needs: Status,
    /// Whether the step can change those neighbours. The generator then returns the chunk
    /// and each neighbour that it changed.
    pub writes: bool,
}

/// What a generator produces, step by step, in order. The kernel reads the neighbours from it,
/// so a generator never loads a chunk itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusPlan {
    steps: Vec<Step>,
}

impl StatusPlan {
    /// A plan of steps with rising statuses. Each step needs neighbours at a status that the plan
    /// has produced already.
    ///
    /// # Errors
    ///
    /// Fails if there are no steps or the statuses do not rise. Fails if a step needs neighbours
    /// at a status above the one before it, or if a radius is more than 127. Fails if a step
    /// that writes its neighbours reaches `full` or needs none of them.
    pub fn new(steps: Vec<Step>) -> Result<Self, WorldError> {
        let bad = |m: String| Err(WorldError::Invalid(m));
        if steps.is_empty() {
            return bad("a status plan has at least one step".to_owned());
        }
        let mut before = Status::Empty;
        for s in &steps {
            if s.status <= before {
                return bad(format!(
                    "step `{}` does not rise above `{}`",
                    s.status.name(),
                    before.name()
                ));
            }
            if s.needs >= s.status {
                return bad(format!(
                    "step `{}` needs neighbours at `{}`",
                    s.status.name(),
                    s.needs.name()
                ));
            }
            if s.radius >= WRITES {
                return bad(format!("step `{}` has too wide a radius", s.status.name()));
            }
            if s.writes && (s.status == Status::Full || s.radius == 0 || s.needs == Status::Empty) {
                return bad(format!(
                    "step `{}` cannot write neighbours",
                    s.status.name()
                ));
            }
            before = s.status;
        }
        Ok(Self { steps })
    }

    /// A plan with one step that reaches `status` with no neighbours, like a flat generator.
    #[must_use]
    pub fn single(status: Status) -> Self {
        Self {
            steps: vec![Step {
                status,
                radius: 0,
                needs: Status::Empty,
                writes: false,
            }],
        }
    }

    /// The steps, lowest status first.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The highest status that the generator reaches.
    #[must_use]
    pub fn last(&self) -> Status {
        self.steps.last().map_or(Status::Empty, |s| s.status)
    }

    /// The highest status below `full`: what the chunks around a chunk must reach before it
    /// is finished and lit. `empty` for a plan with the finishing step alone.
    #[must_use]
    pub fn shared(&self) -> Status {
        let below = self.steps.iter().rfind(|s| s.status < Status::Full);
        below.map_or(Status::Empty, |s| s.status)
    }

    /// The step to `full`, which finishes a chunk that is about to be served.
    #[must_use]
    pub fn finishing(&self) -> Option<Step> {
        let last = self.steps.last().copied();
        last.filter(|s| s.status == Status::Full)
    }

    /// The bytes of the plan: a count, then status, radius and needed status of each step. The
    /// top bit of the radius says that the step writes its neighbours.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![u8::try_from(self.steps.len()).unwrap_or(u8::MAX)];
        for s in &self.steps {
            let writes = if s.writes { WRITES } else { 0 };
            out.extend([s.status as u8, s.radius | writes, s.needs as u8]);
        }
        out
    }

    /// Reads a plan from [`StatusPlan::encode`] bytes.
    ///
    /// # Errors
    ///
    /// Fails on a wrong length, an unknown status or a plan that breaks the rules of [`StatusPlan::new`].
    pub fn decode(bytes: &[u8]) -> Result<Self, WorldError> {
        let (count, rest) = bytes
            .split_first()
            .ok_or(WorldError::Malformed("empty plan"))?;
        if rest.len() != usize::from(*count) * 3 {
            return Err(WorldError::Malformed("plan length"));
        }
        let status = |n: u8| Status::from_u8(n).ok_or(WorldError::Malformed("unknown status"));
        let mut steps = Vec::new();
        for c in rest.as_chunks::<3>().0 {
            steps.push(Step {
                status: status(c[0])?,
                radius: c[1] & !WRITES,
                needs: status(c[2])?,
                writes: c[1] & WRITES != 0,
            });
        }
        Self::new(steps)
    }
}
