//! `fossil`: a buried skeleton with coal or diamond ore grown over it.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::features::template::{
    Placement, Processor, Template, parse_processors, place,
};
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::Rotation;

/// The config of `fossil`.
pub struct Fossil {
    /// Each skeleton with its ore overlay.
    pairs: Vec<(Template, Template)>,
    skeleton_processors: Vec<Processor>,
    overlay_processors: Vec<Processor>,
    max_empty_corners: usize,
}

fn templates(lib: &Library, v: &Value) -> Result<Vec<Template>, DataError> {
    v.as_array()
        .ok_or_else(|| bad("fossil structures"))?
        .iter()
        .map(|id| Template::load(lib, id.as_str().unwrap_or_default()))
        .collect()
}

impl Fossil {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let bases = templates(lib, &v["fossil_structures"])?;
        let overlays = templates(lib, &v["overlay_structures"])?;
        if bases.len() != overlays.len() || bases.is_empty() {
            return Err(bad("fossil structure lists"));
        }
        Ok(Self {
            pairs: bases.into_iter().zip(overlays).collect(),
            skeleton_processors: parse_processors(lib, &v["fossil_processors"])?,
            overlay_processors: parse_processors(lib, &v["overlay_processors"])?,
            max_empty_corners: java::wide_index(
                v["max_empty_corners_allowed"]
                    .as_u64()
                    .ok_or_else(|| bad("max_empty_corners_allowed"))?,
            ),
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let turn = java::index(ctx.random.next_int_bounded(4));
        let index = java::index(ctx.random.next_int_bounded(java::count(self.pairs.len())));
        let (Some(&rotation), Some((base, overlay))) =
            (Rotation::ALL.get(turn), self.pairs.get(index))
        else {
            return false;
        };
        let size = rotation.size(base.size());
        let low = [origin[0] - size[0] / 2, origin[2] - size[2] / 2];
        let mut surface = origin[1];
        for dx in 0..size[0] {
            for dz in 0..size[2] {
                let height = ctx
                    .region
                    .height(Heightmap::OceanFloorWg, low[0] + dx, low[1] + dz);
                surface = surface.min(height);
            }
        }
        let y = (surface - 15 - ctx.random.next_int_bounded(10)).max(ctx.region.min_y() + 10);
        let (near, far) = corners(rotation, base.size());
        // `getZeroPositionWithTransform`: the origin that keeps the box at the low corner.
        let at = [low[0] - near[0], y, low[1] - near[2]];
        let empty = empty_corners(ctx, at, near, far);
        if empty > self.max_empty_corners {
            return false;
        }
        let chunk = [origin[0] >> 4, origin[2] >> 4];
        let bounds = Some((
            [chunk[0] * 16 - 16, ctx.region.min_y(), chunk[1] * 16 - 16],
            [chunk[0] * 16 + 31, ctx.region.max_y(), chunk[1] * 16 + 31],
        ));
        for (template, processors) in [
            (base, &self.skeleton_processors),
            (overlay, &self.overlay_processors),
        ] {
            let placement = Placement {
                bounds,
                ..Placement::new(rotation, processors)
            };
            place(ctx, template, at, &placement);
        }
        true
    }
}

/// The low and high corners of a turned template relative to its origin.
fn corners(rotation: Rotation, size: [i32; 3]) -> ([i32; 3], [i32; 3]) {
    let a = [0, 0, 0];
    let b = rotation.apply([size[0] - 1, size[1] - 1, size[2] - 1]);
    (
        [0, 1, 2].map(|i| a[i].min(b[i])),
        [0, 1, 2].map(|i| a[i].max(b[i])),
    )
}

/// How many of the box's eight corners are air, water or lava.
fn empty_corners(ctx: &Ctx, at: [i32; 3], near: [i32; 3], far: [i32; 3]) -> usize {
    (0..8)
        .filter(|corner| {
            let [x, y, z] = [0, 1, 2].map(|i| {
                let side = if corner >> i & 1 == 0 { near } else { far };
                at[i] + side[i]
            });
            let registry = &ctx.region.shared.registry;
            let state = ctx.region.get(x, y, z);
            registry.has(state, flag::AIR)
                || matches!(registry.name(state), "minecraft:lava" | "minecraft:water")
        })
        .count()
}
