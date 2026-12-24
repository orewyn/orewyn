//! `FeatureSize`: how wide a tree needs free space at each height.

use crate::vanilla::worldgen::features::provider::int_or;
use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::provider::{bad, type_of};

/// `TwoLayersFeatureSize` or `ThreeLayersFeatureSize`.
pub struct Size {
    kind: Kind,
    /// `min_clipped_height`.
    pub min_clipped_height: Option<i32>,
}

enum Kind {
    Two {
        limit: i32,
        lower: i32,
        upper: i32,
    },
    Three {
        limit: i32,
        upper_limit: i32,
        lower: i32,
        middle: i32,
        upper: i32,
    },
}

impl Size {
    pub(super) fn parse(v: &Value) -> Result<Self, DataError> {
        let kind = match type_of(v) {
            "two_layers_feature_size" => Kind::Two {
                limit: int_or(v, "limit", 1),
                lower: int_or(v, "lower_size", 0),
                upper: int_or(v, "upper_size", 1),
            },
            "three_layers_feature_size" => Kind::Three {
                limit: int_or(v, "limit", 1),
                upper_limit: int_or(v, "upper_limit", 1),
                lower: int_or(v, "lower_size", 0),
                middle: int_or(v, "middle_size", 1),
                upper: int_or(v, "upper_size", 1),
            },
            other => return Err(bad(format!("feature size {other}"))),
        };
        Ok(Self {
            kind,
            min_clipped_height: v
                .get("min_clipped_height")
                .and_then(Value::as_i64)
                .map(java::l2i),
        })
    }

    /// `getSizeAtHeight(treeHeight, yo)`.
    #[must_use]
    pub fn at_height(&self, tree_height: i32, yo: i32) -> i32 {
        match self.kind {
            Kind::Two {
                limit,
                lower,
                upper,
            } => {
                if yo < limit {
                    lower
                } else {
                    upper
                }
            }
            Kind::Three {
                limit,
                upper_limit,
                lower,
                middle,
                upper,
            } => {
                if yo < limit {
                    lower
                } else if yo >= tree_height - upper_limit {
                    upper
                } else {
                    middle
                }
            }
        }
    }
}
