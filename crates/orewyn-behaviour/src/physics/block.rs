//! What each block state does to who moves through it.

use std::sync::Arc;
use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::{BlockRegistry, StateInfo};

use crate::vanilla::physics::VanillaPhysics;

/// The fluid in a block state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fluid {
    pub lava: bool,
    /// The eighths of a full block: 8 is a source.
    pub amount: u8,
    pub falling: bool,
}

impl Fluid {
    /// How high the fluid stands in its block: full under more of the same.
    pub(crate) fn height(self, covered: bool) -> f64 {
        if covered {
            1.0
        } else {
            f64::from(f32::from(self.amount) / 9.0)
        }
    }
}

/// What a block does to who is in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Inside {
    #[default]
    Nothing,
    Web,
    BerryBush,
    Honey,
    PowderSnow,
    Bubbles {
        down: bool,
    },
}

/// The blocks whose shape or rule depends on more than their state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Kind {
    #[default]
    Plain,
    Air,
    Ladder,
    Trapdoor {
        open: bool,
    },
    Scaffolding {
        unstable: bool,
    },
    PowderSnow,
    Slime,
    Honey,
    Ice,
    /// A fence, a wall or a fence gate: it reaches above its block.
    Tall {
        fence: bool,
    },
}

/// Everything that movement asks of a block state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Traits {
    /// Friction, speed, jump and bounce.
    pub factors: [f32; 4],
    pub fluid: Option<Fluid>,
    pub inside: Inside,
    pub kind: Kind,
    pub climbable: bool,
    /// Which way a ladder or a trapdoor faces.
    pub facing: u8,
}

/// Those of a block like stone.
const USUAL: [f32; 4] = [0.6, 1.0, 1.0, 0.0];

impl Default for Traits {
    fn default() -> Self {
        Self {
            factors: USUAL,
            fluid: None,
            inside: Inside::Nothing,
            kind: Kind::Air,
            climbable: false,
            facing: 0,
        }
    }
}

/// Vanilla's own `#climbable`, until [`super::VanillaPhysics::with_climbable`] gives that of
/// the world's packs.
const CLIMBABLE: [&str; 9] = [
    "ladder",
    "vine",
    "scaffolding",
    "weeping_vines",
    "weeping_vines_plant",
    "twisting_vines",
    "twisting_vines_plant",
    "cave_vines",
    "cave_vines_plant",
];

impl Traits {
    pub(crate) fn of(
        blocks: &BlockRegistry,
        id: u32,
        factors: &BTreeMap<String, [f32; 4]>,
    ) -> Self {
        let Some(name) = blocks.block_name(id) else {
            return Self::default();
        };
        let property = |wanted: &str| {
            let pairs = blocks.state(id).into_iter().flat_map(StateInfo::pairs);
            let mut found = pairs.filter(|(k, _)| *k == wanted);
            found.next().map(|(_, v)| v)
        };
        let short = name.strip_prefix("minecraft:").unwrap_or(name);
        let is = |wanted: &str| property(wanted) == Some("true");
        Self {
            factors: factors.get(name).copied().unwrap_or(USUAL),
            fluid: fluid(short, property("level"), is("waterlogged")),
            inside: inside(short, is("drag")),
            kind: kind(short, is("open"), is("bottom"), property("distance")),
            climbable: CLIMBABLE.contains(&short),
            facing: match property("facing") {
                Some("south") => 1,
                Some("west") => 2,
                Some("east") => 3,
                _ => 0,
            },
        }
    }
}

fn inside(name: &str, drag: bool) -> Inside {
    match name {
        "cobweb" => Inside::Web,
        "sweet_berry_bush" => Inside::BerryBush,
        "honey_block" => Inside::Honey,
        "powder_snow" => Inside::PowderSnow,
        "bubble_column" => Inside::Bubbles { down: drag },
        _ => Inside::Nothing,
    }
}

fn kind(name: &str, open: bool, bottom: bool, distance: Option<&str>) -> Kind {
    match name {
        "air" | "cave_air" | "void_air" => Kind::Air,
        "ladder" => Kind::Ladder,
        "scaffolding" => Kind::Scaffolding {
            unstable: bottom && distance != Some("0"),
        },
        "powder_snow" => Kind::PowderSnow,
        "slime_block" => Kind::Slime,
        "honey_block" => Kind::Honey,
        "ice" | "packed_ice" | "blue_ice" | "frosted_ice" => Kind::Ice,
        _ if name.ends_with("_trapdoor") => Kind::Trapdoor { open },
        _ if name.ends_with("_wall") || name.ends_with("_fence_gate") => {
            Kind::Tall { fence: false }
        }
        _ if name.ends_with("_fence") => Kind::Tall { fence: true },
        _ => Kind::Plain,
    }
}

fn fluid(name: &str, level: Option<&str>, waterlogged: bool) -> Option<Fluid> {
    let source = |lava| Fluid {
        lava,
        amount: 8,
        falling: false,
    };
    match name {
        "water" | "lava" => {
            let level = level.and_then(|l| l.parse::<u8>().ok()).unwrap_or(0);
            Some(Fluid {
                lava: name == "lava",
                // Levels 1 to 7 flow; from 8 on the fluid falls, as high as a source.
                amount: if level < 8 { 8 - level } else { 8 },
                falling: level >= 8,
            })
        }
        "bubble_column" | "kelp" | "kelp_plant" | "seagrass" | "tall_seagrass" => {
            Some(source(false))
        }
        _ => waterlogged.then(|| source(false)),
    }
}

impl VanillaPhysics {
    /// Climbs the blocks that `climbable` names by their full IDs, such as the members of
    /// the world's `#climbable`, and no other.
    #[must_use]
    pub fn with_climbable(mut self, blocks: &BlockRegistry, climbable: &[Arc<str>]) -> Self {
        let climbable: BTreeSet<&str> = climbable.iter().map(AsRef::as_ref).collect();
        for (id, traits) in (0_u32..).zip(&mut self.traits) {
            let name = blocks.block_name(id);
            traits.climbable = name.is_some_and(|n| climbable.contains(n));
        }
        self
    }

    /// What the state does; air for no block.
    pub(crate) fn traits_of(&self, state: Option<u32>) -> Traits {
        state
            .and_then(|s| usize::try_from(s).ok())
            .and_then(|s| self.traits.get(s))
            .copied()
            .unwrap_or_default()
    }
}
