//! Reading a placement modifier from JSON.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::{BlockPredicate, Dir, HeightProvider, Heightmap, IntProvider, Modifier};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::provider::{bad, type_of};
use crate::vanilla::worldgen::features::registry::StateRegistry;

fn offset_provider(v: &Value, key: &str) -> Result<IntProvider, DataError> {
    v.get(key)
        .map_or(Ok(IntProvider::Constant(0)), IntProvider::parse)
}

impl Modifier {
    /// Reads a modifier.
    ///
    /// # Errors
    /// For an unknown type or a malformed field.
    pub fn parse(registry: &StateRegistry, v: &Value) -> Result<Self, DataError> {
        let heightmap = |key: &str| {
            Heightmap::parse(v[key].as_str().unwrap_or_default()).ok_or_else(|| bad("heightmap"))
        };
        let int = |key: &str, default: i64| {
            java::l2i(v.get(key).and_then(Value::as_i64).unwrap_or(default))
        };
        Ok(match type_of(v) {
            "biome" => Self::Biome,
            "in_square" => Self::InSquare,
            "count" => Self::Count(IntProvider::parse(&v["count"])?),
            "count_on_every_layer" => Self::CountOnEveryLayer(IntProvider::parse(&v["count"])?),
            "heightmap" => Self::Heightmap(heightmap("heightmap")?),
            "height_range" => Self::HeightRange(HeightProvider::parse(&v["height"])?),
            "block_predicate_filter" => {
                Self::Filter(BlockPredicate::parse(registry, &v["predicate"])?)
            }
            "offset" => Self::Offset(
                offset_provider(v, "x")?,
                offset_provider(v, "y")?,
                offset_provider(v, "z")?,
            ),
            "rarity_filter" => Self::Rarity(int("chance", 1)),
            "random_chance" => Self::RandomChance(java::d2f(v["chance"].as_f64().unwrap_or(0.0))),
            "surface_water_depth_filter" => Self::SurfaceWaterDepth(int("max_water_depth", 0)),
            "environment_scan" => Self::EnvironmentScan {
                direction: Dir::parse(v["direction_of_search"].as_str().unwrap_or_default())
                    .ok_or_else(|| bad("direction"))?,
                target: BlockPredicate::parse(registry, &v["target_condition"])?,
                allowed: match v.get("allowed_search_condition") {
                    Some(p) => BlockPredicate::parse(registry, p)?,
                    None => BlockPredicate::True,
                },
                max_steps: int("max_steps", 1),
            },
            "noise_threshold_count" => Self::NoiseThresholdCount {
                level: v["noise_level"].as_f64().unwrap_or(0.0),
                below: int("below_noise", 0),
                above: int("above_noise", 0),
            },
            "noise_based_count" => Self::NoiseBasedCount {
                ratio: int("noise_to_count_ratio", 0),
                factor: v["noise_factor"].as_f64().unwrap_or(1.0),
                offset: v["noise_offset"].as_f64().unwrap_or(0.0),
            },
            "surface_relative_threshold_filter" => Self::SurfaceRelative(
                heightmap("heightmap")?,
                int("min_inclusive", i64::from(i32::MIN)),
                int("max_inclusive", i64::from(i32::MAX)),
            ),
            "cuboid" => Self::Cuboid {
                xz_size: IntProvider::parse(&v["xz_size"])?,
                y_size: IntProvider::parse(&v["y_size"])?,
                edges: v["include_edges"].as_bool().unwrap_or(true),
                interior: v["include_interior"].as_bool().unwrap_or(true),
            },
            "fixed_placement" => Self::Fixed(
                v["positions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| [0, 1, 2].map(|i| java::l2i(p[i].as_i64().unwrap_or(0))))
                    .collect(),
            ),
            "randomly_selected" => Self::RandomlySelected(
                v["placements"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|m| Self::parse(registry, m))
                    .collect::<Result<_, _>>()?,
            ),
            other => return Err(bad(format!("placement modifier {other}"))),
        })
    }
}
