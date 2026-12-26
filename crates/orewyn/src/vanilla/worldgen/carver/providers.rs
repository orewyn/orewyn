//! The value providers that carvers use: float, int and height providers and vertical anchors.

use serde_json::Value;

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::state::Anchors;

fn bad(what: &str) -> DataError {
    DataError::invalid(format!("carver data: {what}"))
}

/// `VerticalAnchor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalAnchor {
    /// A Y.
    Absolute(i32),
    /// Blocks above the lowest Y.
    AboveBottom(i32),
    /// Blocks below the highest Y.
    BelowTop(i32),
    /// Blocks above the sea level.
    RelativeToSeaLevel(i32),
}

impl VerticalAnchor {
    /// Reads an anchor from JSON: `{"absolute": 5}`, `{"above_bottom": 8}` and so on.
    ///
    /// # Errors
    /// When no known key is present.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        let offset = |key: &str| {
            v.get(key)
                .and_then(Value::as_i64)
                .and_then(|i| i32::try_from(i).ok())
        };
        if let Some(o) = offset("absolute") {
            Ok(Self::Absolute(o))
        } else if let Some(o) = offset("above_bottom") {
            Ok(Self::AboveBottom(o))
        } else if let Some(o) = offset("below_top") {
            Ok(Self::BelowTop(o))
        } else if let Some(o) = offset("relative_to_sea_level") {
            Ok(Self::RelativeToSeaLevel(o))
        } else {
            Err(bad("vertical anchor"))
        }
    }

    /// `resolveY(context)`.
    #[must_use]
    pub fn resolve(self, context: Anchors) -> i32 {
        match self {
            Self::Absolute(o) => o,
            Self::AboveBottom(o) => context.min_y + o,
            Self::BelowTop(o) => context.min_y + context.height - 1 - o,
            Self::RelativeToSeaLevel(o) => context.sea_level + o,
        }
    }
}
