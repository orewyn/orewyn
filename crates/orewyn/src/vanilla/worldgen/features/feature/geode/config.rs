//! Reading the config of `geode`, with vanilla's defaults.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::{BlockSet, DataError, Geode, IntProvider, Library, StateProvider, bad, parse_state};

impl Geode {
    /// Reads the config.
    pub(in crate::vanilla::worldgen::features::feature) fn parse(
        lib: &Library,
        v: &Value,
    ) -> Result<Self, DataError> {
        let blocks = &v["blocks"];
        let provider = |k: &str| StateProvider::parse(lib, &blocks[k]);
        let number = |obj: &str, k: &str, d: f64| v[obj][k].as_f64().unwrap_or(d);
        let top = |k: &str, d: f64| v[k].as_f64().unwrap_or(d);
        let ints = |k: &str, min: i32, max: i32| match v.get(k) {
            Some(p) => IntProvider::parse(p),
            None => Ok(IntProvider::Uniform(min, max)),
        };
        let placements = blocks["inner_placements"]
            .as_array()
            .ok_or_else(|| bad("inner_placements"))?
            .iter()
            .map(|s| parse_state(&lib.shared.registry, s))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            filling: provider("filling_provider")?,
            inner: provider("inner_layer_provider")?,
            alternate_inner: provider("alternate_inner_layer_provider")?,
            middle: provider("middle_layer_provider")?,
            outer: provider("outer_layer_provider")?,
            placements,
            cannot_replace: BlockSet::parse(&blocks["cannot_replace"])?,
            invalid: BlockSet::parse(&blocks["invalid_blocks"])?,
            layers: [
                number("layers", "filling", 1.7),
                number("layers", "inner_layer", 2.2),
                number("layers", "middle_layer", 3.2),
                number("layers", "outer_layer", 4.2),
            ],
            crack_chance: number("crack", "generate_crack_chance", 1.0),
            crack_size: number("crack", "base_crack_size", 2.0),
            crack_offset: java::d2i(number("crack", "crack_point_offset", 2.0)),
            potential_chance: java::d2f(top("use_potential_placements_chance", 0.35)),
            alternate_chance: java::d2f(top("use_alternate_layer0_chance", 0.0)),
            require_alternate: v["placements_require_layer0_alternate"]
                .as_bool()
                .unwrap_or(true),
            wall_distance: ints("outer_wall_distance", 4, 5)?,
            points: ints("distribution_points", 3, 4)?,
            point_offset: ints("point_offset", 1, 2)?,
            offsets: (
                java::d2i(top("min_gen_offset", -16.0)),
                java::d2i(top("max_gen_offset", 16.0)),
            ),
            noise_multiplier: top("noise_multiplier", 0.05),
            invalid_threshold: java::l2i(
                v["invalid_blocks_threshold"]
                    .as_i64()
                    .ok_or_else(|| bad("invalid_blocks_threshold"))?,
            ),
        })
    }
}
