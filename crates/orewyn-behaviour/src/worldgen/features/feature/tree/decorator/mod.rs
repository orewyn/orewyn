//! Tree decorators.

mod attached;
mod ground;
mod misc;
mod shelf;
mod vines;

use crate::vanilla::worldgen::features::provider::{float, int_or};
use serde_json::Value;

use super::placer::{Kind, Placer};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::pos::Pos;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{bad, type_of};
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::features::state_provider::StateProvider;

/// A `TreeDecorator`.
pub enum Decorator {
    TrunkVine,
    LeaveVine(f32),
    Cocoa(f32),
    Beehive(f32),
    PaleMoss(f32, f32, f32),
    CreakingHeart(f32),
    ShelfMushroom(f32),
    AlterGround(StateProvider),
    PlaceOnGround {
        tries: i32,
        radius: i32,
        height: i32,
        provider: StateProvider,
    },
    AttachedToLeaves(attached::ToLeaves),
    AttachedToLogs(attached::ToLogs),
}

/// What a tree decorator works on.
pub struct Context<'p, 'a> {
    /// The placement.
    pub p: &'p mut Placer<'a>,
    /// Trunk blocks, sorted by Y.
    pub logs: Vec<Pos>,
    /// Foliage blocks, sorted by Y.
    pub leaves: Vec<Pos>,
    /// Root blocks, sorted by Y.
    pub roots: Vec<Pos>,
}

impl Context<'_, '_> {
    pub(super) fn set(&mut self, pos: Pos, state: State) {
        self.p.put(Kind::Decoration, pos, state);
    }

    pub(super) fn is_air(&self, pos: Pos) -> bool {
        self.p.is_air(pos)
    }

    pub(super) fn is_replaceable(&self, pos: Pos) -> bool {
        self.p.region.has(pos[0], pos[1], pos[2], flag::REPLACEABLE)
    }

    pub(super) fn water_nearby(&self, pos: Pos) -> bool {
        let at = |d: Option<Dir>| {
            let q = d.map_or(pos, |d| d.from(pos));
            self.p.is_block(q, "minecraft:water")
        };
        at(None)
            || at(Some(Dir::East))
            || at(Some(Dir::West))
            || at(Some(Dir::North))
            || at(Some(Dir::South))
    }

    /// The default state of a block with properties set.
    pub(super) fn block(&self, name: &str, props: &[(&str, &str)]) -> State {
        let reg = &self.p.region.shared.registry;
        let mut s = reg.default_state(name).unwrap_or(0);
        for (k, v) in props {
            s = reg.with(s, k, v);
        }
        s
    }

    /// The lowest trunk or root blocks of a tree.
    pub(super) fn lowest_trunk_or_root(&self) -> Vec<Pos> {
        if self.roots.is_empty() {
            self.logs.clone()
        } else if !self.logs.is_empty() && self.roots[0][1] == self.logs[0][1] {
            self.logs.iter().chain(&self.roots).copied().collect()
        } else {
            self.roots.clone()
        }
    }
}

impl Decorator {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(match type_of(v) {
            "trunk_vine" => Self::TrunkVine,
            "leave_vine" => Self::LeaveVine(float(v, "probability")?),
            "cocoa" => Self::Cocoa(float(v, "probability")?),
            "beehive" => Self::Beehive(float(v, "probability")?),
            "pale_moss" => Self::PaleMoss(
                float(v, "leaves_probability")?,
                float(v, "trunk_probability")?,
                float(v, "ground_probability")?,
            ),
            "creaking_heart" => Self::CreakingHeart(float(v, "probability")?),
            "shelf_mushroom" => Self::ShelfMushroom(float(v, "probability")?),
            "alter_ground" => Self::AlterGround(StateProvider::parse(lib, &v["provider"])?),
            "place_on_ground" => Self::PlaceOnGround {
                tries: int_or(v, "tries", 128),
                radius: int_or(v, "radius", 2),
                height: int_or(v, "height", 1),
                provider: StateProvider::parse(lib, &v["block_state_provider"])?,
            },
            "attached_to_leaves" => Self::AttachedToLeaves(attached::ToLeaves::parse(lib, v)?),
            "attached_to_logs" => Self::AttachedToLogs(attached::ToLogs::parse(lib, v)?),
            other => return Err(bad(format!("tree decorator {other}"))),
        })
    }

    /// `place(context)`.
    pub fn place(&self, c: &mut Context) {
        match self {
            Self::TrunkVine => vines::trunk_vine(c),
            Self::LeaveVine(prob) => vines::leave_vine(c, *prob),
            Self::Cocoa(prob) => vines::cocoa(c, *prob),
            Self::Beehive(prob) => vines::beehive(c, *prob),
            Self::PaleMoss(l, t, g) => misc::pale_moss(c, *l, *t, *g),
            Self::CreakingHeart(prob) => misc::creaking_heart(c, *prob),
            Self::ShelfMushroom(prob) => shelf::place(c, *prob),
            Self::AlterGround(provider) => ground::alter_ground(c, provider),
            Self::PlaceOnGround {
                tries,
                radius,
                height,
                provider,
            } => ground::place_on_ground(c, *tries, *radius, *height, provider),
            Self::AttachedToLeaves(d) => d.place(c),
            Self::AttachedToLogs(d) => d.place(c),
        }
    }
}
