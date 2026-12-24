//! The features that place other placed features.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::{Library, PlacedFeature};
use crate::vanilla::worldgen::features::placed::place_placed;
use crate::vanilla::worldgen::features::provider::{Weighted, bad};
use crate::vanilla::worldgen::random::RandomSource;

/// A selector of placed features.
pub enum Select {
    /// `random_selector`: the first feature whose chance the draw beats, else the default.
    Random(Vec<(f32, Arc<PlacedFeature>)>, Arc<PlacedFeature>),
    /// `weighted_random_selector`.
    Weighted(Weighted<Arc<PlacedFeature>>),
    /// `simple_random_selector`.
    Simple(Vec<Arc<PlacedFeature>>),
    /// `random_boolean_selector`: true, false.
    Boolean(Arc<PlacedFeature>, Arc<PlacedFeature>),
    /// `sequence`: all, stopping at the first that fails.
    Sequence(Vec<Arc<PlacedFeature>>),
    /// `overlay`: all.
    Overlay(Vec<Arc<PlacedFeature>>),
}

fn list(lib: &Library, v: &Value) -> Result<Vec<Arc<PlacedFeature>>, DataError> {
    v.as_array()
        .ok_or_else(|| bad("feature list"))?
        .iter()
        .map(|f| lib.placed_from(f))
        .collect()
}

impl Select {
    pub(super) fn parse(lib: &Library, ty: &str, v: &Value) -> Result<Self, DataError> {
        Ok(match ty {
            "random_selector" => {
                let mut features = Vec::new();
                for f in v["features"].as_array().into_iter().flatten() {
                    let chance = java::d2f(f["chance"].as_f64().ok_or_else(|| bad("chance"))?);
                    features.push((chance, lib.placed_from(&f["feature"])?));
                }
                Self::Random(features, lib.placed_from(&v["default"])?)
            }
            "weighted_random_selector" => {
                let mut features = Vec::new();
                for f in v["features"].as_array().into_iter().flatten() {
                    let weight = java::l2i(f["weight"].as_i64().unwrap_or(1));
                    features.push((lib.placed_from(&f["data"])?, weight));
                }
                Self::Weighted(Weighted::new(features))
            }
            "simple_random_selector" => Self::Simple(list(lib, &v["features"])?),
            "random_boolean_selector" => Self::Boolean(
                lib.placed_from(&v["feature_true"])?,
                lib.placed_from(&v["feature_false"])?,
            ),
            "sequence" => Self::Sequence(list(lib, &v["features"])?),
            _ => Self::Overlay(list(lib, &v["features"])?),
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        match self {
            Self::Random(features, default) => {
                for (chance, feature) in features {
                    if ctx.random.next_float() < *chance {
                        return place_placed(ctx, feature, origin, None);
                    }
                }
                place_placed(ctx, default, origin, None)
            }
            Self::Weighted(features) => features
                .pick(ctx.random)
                .is_some_and(|f| place_placed(ctx, f, origin, None)),
            Self::Simple(features) => {
                let i = java::index(ctx.random.next_int_bounded(java::count(features.len())));
                place_placed(ctx, &features[i], origin, None)
            }
            Self::Boolean(t, f) => {
                let pick = if ctx.random.next_boolean() { t } else { f };
                place_placed(ctx, pick, origin, None)
            }
            Self::Sequence(features) => {
                for f in features {
                    if !place_placed(ctx, f, origin, None) {
                        return false;
                    }
                }
                true
            }
            Self::Overlay(features) => {
                let mut any = false;
                for f in features {
                    any |= place_placed(ctx, f, origin, None);
                }
                any
            }
        }
    }
}
