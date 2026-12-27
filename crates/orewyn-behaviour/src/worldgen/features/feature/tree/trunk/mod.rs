//! Trunk placers.

mod bending;
mod cherry;
mod dark_oak;
mod fancy;
mod poplar;
mod straight;
mod upwards;

use crate::vanilla::worldgen::features::provider::{int, int_provider};
use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::foliage::Attachment;
use super::placer::{Kind, Placer};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::pos::Pos;
use crate::vanilla::worldgen::features::provider::{IntProvider, bad, type_of};
use crate::vanilla::worldgen::random::RandomSource;

/// The kind of a trunk placer and what it needs beyond the height.
enum Shape {
    Straight(IntProvider),
    Giant,
    MegaJungle,
    DarkOak,
    Bending(i32, IntProvider),
    Forking,
    Fancy,
    Cherry(cherry::Cherry),
    Upwards(upwards::Upwards),
    Poplar(IntProvider, IntProvider),
}

/// A `TrunkPlacer`.
pub struct Trunk {
    base: i32,
    rand_a: i32,
    rand_b: i32,
    shape: Shape,
}

impl Trunk {
    pub(super) fn parse(v: &Value) -> Result<Self, DataError> {
        let shape = match type_of(v) {
            "straight_trunk_placer" => Shape::Straight(
                v.get("trunk_width")
                    .map_or(Ok(IntProvider::Constant(1)), IntProvider::parse)?,
            ),
            "giant_trunk_placer" => Shape::Giant,
            "mega_jungle_trunk_placer" => Shape::MegaJungle,
            "dark_oak_trunk_placer" => Shape::DarkOak,
            "bending_trunk_placer" => Shape::Bending(
                v.get("min_height_for_leaves")
                    .and_then(Value::as_i64)
                    .map_or(1, java::l2i),
                int_provider(v, "bend_length")?,
            ),
            "forking_trunk_placer" => Shape::Forking,
            "fancy_trunk_placer" => Shape::Fancy,
            "cherry_trunk_placer" => Shape::Cherry(cherry::Cherry::parse(v)?),
            "upwards_branching_trunk_placer" => Shape::Upwards(upwards::Upwards::parse(v)?),
            "poplar_trunk_placer" => Shape::Poplar(
                int_provider(v, "trunk_height_above_branches")?,
                int_provider(v, "branch_amount")?,
            ),
            other => return Err(bad(format!("trunk placer {other}"))),
        };
        Ok(Self {
            base: int(v, "base_height")?,
            rand_a: int(v, "height_rand_a")?,
            rand_b: int(v, "height_rand_b")?,
            shape,
        })
    }

    /// `getTreeHeight(random)`.
    pub fn tree_height<R: RandomSource>(&self, random: &mut R) -> i32 {
        self.base
            + random.next_int_bounded(self.rand_a + 1)
            + random.next_int_bounded(self.rand_b + 1)
    }

    /// Whether a log may go here.
    pub(super) fn valid_tree_pos(&self, p: &Placer, pos: Pos) -> bool {
        p.valid_tree_pos(pos)
            || match &self.shape {
                Shape::Upwards(u) => u.grows_through(p, pos),
                _ => false,
            }
    }

    /// Whether the position is free for the trunk.
    pub(super) fn is_free(&self, p: &Placer, pos: Pos) -> bool {
        self.valid_tree_pos(p, pos) || p.in_tag(pos, "logs")
    }

    /// `placeLog(..., stateModifier)`: the log, with the axis changed when `axis` is given.
    pub(super) fn place_log(&self, p: &mut Placer, pos: Pos, axis: Option<&str>) -> bool {
        if !self.valid_tree_pos(p, pos) {
            return false;
        }
        let providers = p.providers;
        let mut state = providers.trunk.get(p.region, p.random, pos);
        if let Some(a) = axis {
            state = p.with(state, "axis", a);
        }
        p.put(Kind::Trunk, pos, state);
        true
    }

    /// Places a log where the position is free.
    pub(super) fn place_log_if_free(&self, p: &mut Placer, pos: Pos) {
        if self.is_free(p, pos) {
            self.place_log(p, pos, None);
        }
    }

    /// `placeBelowTrunkBlock(pos)` where `pos` is the block below the trunk.
    pub(super) fn place_below(p: &mut Placer, pos: Pos) {
        let providers = p.providers;
        if let Some(below) = &providers.below_trunk
            && let Some(state) = below.get_optional(p.region, p.random, pos)
        {
            p.put(Kind::Trunk, pos, state);
        }
    }

    /// Places the trunk.
    pub fn place(&self, p: &mut Placer, tree_height: i32, origin: Pos) -> Vec<Attachment> {
        match &self.shape {
            Shape::Straight(width) => straight::place(self, p, width, tree_height, origin),
            Shape::Giant => straight::giant(self, p, tree_height, origin),
            Shape::MegaJungle => straight::mega_jungle(self, p, tree_height, origin),
            Shape::DarkOak => dark_oak::place(self, p, tree_height, origin),
            Shape::Bending(min, bend) => bending::bending(self, p, *min, bend, tree_height, origin),
            Shape::Forking => bending::forking(self, p, tree_height, origin),
            Shape::Fancy => fancy::place(self, p, tree_height, origin),
            Shape::Cherry(c) => c.place(self, p, tree_height, origin),
            Shape::Upwards(u) => u.place(self, p, tree_height, origin),
            Shape::Poplar(above, count) => {
                poplar::place(self, p, above, count, tree_height, origin)
            }
        }
    }
}

/// The set of blocks of a `HolderSet<Block>` field.
pub(super) fn block_set(v: &Value, key: &str) -> Result<BlockSet, DataError> {
    BlockSet::parse(v.get(key).ok_or_else(|| bad(key))?)
}
