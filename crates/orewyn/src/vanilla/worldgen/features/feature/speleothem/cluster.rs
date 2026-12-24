//! `speleothem_cluster`: columns of stalactites and stalagmites around a point.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::{Blocks, open_at};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::provider::{FloatProvider, IntProvider, bad};

/// `PlacementMode`: which surfaces a cluster grows from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Both,
    Floor,
    Ceiling,
}

/// Which surfaces a cluster grows from, and how.
#[derive(Clone, Copy)]
pub(super) struct Options {
    pub(super) mode: Mode,
    pub(super) attached: bool,
    pub(super) water: bool,
}

/// The config of `speleothem_cluster`.
pub struct Cluster {
    pub(super) blocks: Blocks,
    pub(super) search_range: i32,
    pub(super) height: IntProvider,
    radius: IntProvider,
    pub(super) max_difference: i32,
    pub(super) deviation: i32,
    pub(super) thickness: IntProvider,
    density: FloatProvider,
    wetness: FloatProvider,
    edge_chance: f32,
    edge_distance: i32,
    pub(super) bias_distance: i32,
    pub(super) options: Options,
}

/// What one cluster draws before its columns.
#[derive(Clone, Copy)]
pub(super) struct Draw {
    pub(super) height: i32,
    pub(super) wetness: f32,
    pub(super) density: f32,
}

impl Cluster {
    pub(in crate::vanilla::worldgen::features::feature) fn parse(
        lib: &Library,
        v: &Value,
    ) -> Result<Self, DataError> {
        let int = |k: &str| v[k].as_i64().map(java::l2i).ok_or_else(|| bad(k));
        let options = &v["placement_options"];
        let mode = match options["placement_mode"].as_str() {
            Some("floor_only") => Mode::Floor,
            Some("ceiling_only") => Mode::Ceiling,
            _ => Mode::Both,
        };
        Ok(Self {
            blocks: Blocks::parse(lib, v)?,
            search_range: int("floor_to_ceiling_search_range")?,
            height: IntProvider::parse(&v["height"])?,
            radius: IntProvider::parse(&v["radius"])?,
            max_difference: int("max_stalagmite_stalactite_height_diff")?,
            deviation: int("height_deviation")?,
            thickness: IntProvider::parse(&v["speleothem_block_layer_thickness"])?,
            density: FloatProvider::parse(&v["density"])?,
            wetness: FloatProvider::parse(&v["wetness"])?,
            edge_chance: java::d2f(
                v["chance_of_speleothem_at_max_distance_from_center"]
                    .as_f64()
                    .ok_or_else(|| bad("edge chance"))?,
            ),
            edge_distance: int("max_distance_from_edge_affecting_chance_of_speleothem")?,
            bias_distance: int("max_distance_from_center_affecting_height_bias")?,
            options: Options {
                mode,
                attached: options["base_block_transformer"].as_str() == Some("set_attached"),
                water: options["allow_water_placement"].as_bool().unwrap_or(true),
            },
        })
    }

    pub(in crate::vanilla::worldgen::features::feature) fn place(
        &self,
        ctx: &mut Ctx,
        origin: [i32; 3],
    ) -> bool {
        if !open_at(ctx.region, origin) {
            return false;
        }
        let height = self.height.sample(ctx.random);
        let wetness = self.wetness.sample(ctx.random);
        let density = self.density.sample(ctx.random);
        let draw = Draw {
            height,
            wetness,
            density,
        };
        let x_radius = self.radius.sample(ctx.random);
        let z_radius = self.radius.sample(ctx.random);
        for dx in -x_radius..=x_radius {
            for dz in -z_radius..=z_radius {
                let edge = (x_radius - dx.abs()).min(z_radius - dz.abs());
                let t = (java::i2f(edge) / java::i2f(self.edge_distance)).clamp(0.0, 1.0);
                let chance = f64::from(self.edge_chance + t * (1.0 - self.edge_chance));
                let pos = [origin[0] + dx, origin[1], origin[2] + dz];
                self.column(ctx, pos, (dx.abs() + dz.abs(), chance), draw);
            }
        }
        true
    }
}
