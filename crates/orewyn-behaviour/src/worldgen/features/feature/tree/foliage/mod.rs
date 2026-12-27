//! Foliage placers.

mod cherry;
mod poplar;
mod shapes;

use crate::vanilla::worldgen::features::provider::{float, int, int_provider};
use serde_json::Value;

use super::placer::{Kind, Placer};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::pos::{Pos, off};
use crate::vanilla::worldgen::features::provider::{IntProvider, bad, type_of};
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

/// Where a foliage blob attaches.
#[derive(Clone, Copy, Debug)]
pub struct Attachment {
    /// The position.
    pub pos: Pos,
    /// The offset of the radius.
    pub radius_offset: i32,
    /// The offset of the foliage height.
    pub height_offset: i32,
    /// The size of the trunk along x.
    pub size_x: i32,
    /// The size of the trunk along z.
    pub size_z: i32,
}

impl Attachment {
    /// `new FoliageAttachment(pos, radiusOffsetXZ, doubleTrunk)`.
    #[must_use]
    pub fn new(pos: Pos, radius_offset: i32, double_trunk: bool) -> Self {
        let size = if double_trunk { 2 } else { 1 };
        Self::sized(pos, radius_offset, size, size)
    }

    /// `new FoliageAttachment(pos, radiusOffsetXZ, sizeX, sizeZ)`.
    #[must_use]
    pub fn sized(pos: Pos, radius_offset: i32, size_x: i32, size_z: i32) -> Self {
        Self {
            pos,
            radius_offset,
            height_offset: 0,
            size_x,
            size_z,
        }
    }

    /// Whether the trunk is two by two.
    #[must_use]
    pub fn double_trunk(&self) -> bool {
        self.size_x == 2 && self.size_z == 2
    }
}

/// The type of a foliage placer and its own config.
pub(super) enum Shape {
    Blob(i32),
    Bush(i32),
    Acacia,
    Fancy(i32),
    Pine(IntProvider),
    Spruce(IntProvider),
    MegaPine(IntProvider),
    DarkOak,
    MegaJungle(i32),
    RandomSpread(IntProvider, i32),
    Cherry(cherry::Cherry),
    Poplar(IntProvider, f32),
}

/// A `FoliagePlacer`.
pub struct Foliage {
    radius: IntProvider,
    offset: IntProvider,
    pub(super) shape: Shape,
}

impl Foliage {
    pub(super) fn parse(v: &Value) -> Result<Self, DataError> {
        let shape = match type_of(v) {
            "blob_foliage_placer" => Shape::Blob(int(v, "height")?),
            "bush_foliage_placer" => Shape::Bush(int(v, "height")?),
            "acacia_foliage_placer" => Shape::Acacia,
            "fancy_foliage_placer" => Shape::Fancy(int(v, "height")?),
            "pine_foliage_placer" => Shape::Pine(int_provider(v, "height")?),
            "spruce_foliage_placer" => Shape::Spruce(int_provider(v, "trunk_height")?),
            "mega_pine_foliage_placer" => Shape::MegaPine(int_provider(v, "crown_height")?),
            "dark_oak_foliage_placer" => Shape::DarkOak,
            "jungle_foliage_placer" => Shape::MegaJungle(int(v, "height")?),
            "random_spread_foliage_placer" => Shape::RandomSpread(
                int_provider(v, "foliage_height")?,
                int(v, "leaf_placement_attempts")?,
            ),
            "cherry_foliage_placer" => Shape::Cherry(cherry::Cherry::parse(v)?),
            "poplar_foliage_placer" => {
                Shape::Poplar(int_provider(v, "height")?, float(v, "side_hole_chance")?)
            }
            other => return Err(bad(format!("foliage placer {other}"))),
        };
        Ok(Self {
            radius: int_provider(v, "radius")?,
            offset: int_provider(v, "offset")?,
            shape,
        })
    }

    /// `foliageHeight(random, treeHeight, tree)`.
    pub fn height(&self, random: &mut WorldgenRandom, tree_height: i32) -> i32 {
        match &self.shape {
            Shape::Blob(h) | Shape::Bush(h) | Shape::Fancy(h) | Shape::MegaJungle(h) => *h,
            Shape::Acacia => 0,
            Shape::DarkOak => 4,
            Shape::Pine(h)
            | Shape::MegaPine(h)
            | Shape::RandomSpread(h, _)
            | Shape::Poplar(h, _) => h.sample(random),
            Shape::Spruce(trunk) => 4.max(tree_height - trunk.sample(random)),
            Shape::Cherry(c) => c.height.sample(random),
        }
    }

    /// `foliageRadius(random, trunkHeight)`.
    pub fn leaf_radius(&self, random: &mut WorldgenRandom, trunk_height: i32) -> i32 {
        let r = self.radius.sample(random);
        if matches!(self.shape, Shape::Pine(_)) {
            r + random.next_int_bounded((trunk_height + 1).max(1))
        } else {
            r
        }
    }

    /// `createFoliage(...)` with the offset drawn first.
    pub fn create(&self, p: &mut Placer, att: &Attachment, foliage_height: i32, leaf_radius: i32) {
        let offset = self.offset.sample(p.random);
        let args = shapes::Args {
            att: *att,
            foliage_height,
            leaf_radius,
            offset,
        };
        match &self.shape {
            Shape::Cherry(c) => c.create(p, &args),
            Shape::Poplar(_, hole) => poplar::create(p, &args, *hole),
            _ => shapes::create(self, p, &args),
        }
    }
}

/// Places one leaf where it may.
pub(super) fn try_place_leaf(p: &mut Placer, pos: Pos) -> bool {
    let persistent = {
        let reg = &p.region.shared.registry;
        reg.get(p.get(pos), "persistent") == Some("true")
    };
    if persistent || !p.valid_tree_pos(pos) {
        return false;
    }
    let providers = p.providers;
    let Some(foliage) = &providers.foliage else {
        return false;
    };
    let mut state = foliage.get(p.region, p.random, pos);
    state = p.waterlogged(state, pos, true);
    p.put(Kind::Foliage, pos, state);
    true
}

/// A row of leaves with a skip rule that sees the signed offsets.
pub(super) fn leaves_row(
    p: &mut Placer,
    origin: Pos,
    radius: i32,
    y: i32,
    double_trunk: bool,
    mut skip: impl FnMut(&mut WorldgenRandom, i32, i32, i32) -> bool,
) {
    let extra = i32::from(double_trunk);
    for dx in -radius..=radius + extra {
        for dz in -radius..=radius + extra {
            if !skip(p.random, dx, y, dz) {
                try_place_leaf(p, off(origin, dx, y, dz));
            }
        }
    }
}
