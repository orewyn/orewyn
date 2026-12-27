//! Dimension types: what the chunk model, the light engine and the edge need to know about the
//! dimension of a world ([ADR-0106](../../../docs/adr/ADR-0106-dimension-types-in-the-world-config.md)).

use crate::world::prelude::*;

/// The extent of a dimension as a chunk needs it. It has the lowest block and the height, both
/// multiples of 16, and whether the sky lights it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimension {
    /// The lowest block y.
    pub min_y: i32,
    /// The number of blocks from the lowest to the highest.
    pub height: i32,
    /// Whether chunks have sky light.
    pub sky_light: bool,
}

impl Dimension {
    /// The overworld: from -64, 384 blocks high.
    pub const OVERWORLD: Self = Self {
        min_y: -64,
        height: 384,
        sky_light: true,
    };

    /// The Nether: from 0, 256 blocks high, without sky light.
    pub const NETHER: Self = Self {
        min_y: 0,
        height: 256,
        sky_light: false,
    };

    /// The End: from 0, 256 blocks high.
    pub const END: Self = Self {
        min_y: 0,
        height: 256,
        sky_light: true,
    };

    /// The extent of a vanilla dimension type. It is the overworld's for any other name.
    #[must_use]
    pub fn vanilla(dimension_type: &str) -> Self {
        match dimension_type {
            DimensionType::THE_NETHER => Self::NETHER,
            DimensionType::THE_END => Self::END,
            _ => Self::OVERWORLD,
        }
    }

    /// The number of chunk sections.
    #[must_use]
    pub fn sections(self) -> usize {
        usize::try_from(self.height / 16).unwrap_or(0)
    }

    /// Whether the extent is a whole number of chunk sections, at least one, and not huge.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.height > 0 && self.height <= 4096 && self.height % 16 == 0 && self.min_y % 16 == 0
    }
}

/// A dimension type of the vanilla data (`data/minecraft/dimension_type/*.json`).
#[derive(Debug, Clone, PartialEq)]
pub struct DimensionType {
    /// The ID, such as `minecraft:the_nether`.
    pub id: String,
    /// The height and the sky light.
    pub extent: Dimension,
    /// The height that portals, chorus fruit and features stay below.
    pub logical_height: i32,
    /// Whether a ceiling of bedrock closes the dimension.
    pub has_ceiling: bool,
    /// The light that the client adds everywhere.
    pub ambient_light: f32,
}

impl DimensionType {
    /// `minecraft:overworld`.
    pub const OVERWORLD: &'static str = "minecraft:overworld";
    /// `minecraft:the_nether`.
    pub const THE_NETHER: &'static str = "minecraft:the_nether";
    /// `minecraft:the_end`.
    pub const THE_END: &'static str = "minecraft:the_end";

    /// Reads the data file of the dimension type `id`.
    ///
    /// # Errors
    ///
    /// Fails if the file is not JSON, lacks a key, or has a height that a chunk cannot have.
    #[cfg(feature = "report")]
    pub fn from_json(id: &str, text: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let int = |key: &str| {
            v[key]
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(|| format!("`{key}` is missing or not an integer"))
        };
        let flag = |key: &str| {
            v[key]
                .as_bool()
                .ok_or_else(|| format!("`{key}` is missing or not true or false"))
        };
        let extent = Dimension {
            min_y: int("min_y")?,
            height: int("height")?,
            sky_light: flag("has_skylight")?,
        };
        if !extent.is_valid() {
            return Err(format!(
                "{extent:?} is not a whole number of chunk sections"
            ));
        }
        #[allow(clippy::cast_possible_truncation, reason = "a light level of 0 to 1")]
        let ambient_light = v["ambient_light"]
            .as_f64()
            .ok_or("`ambient_light` is missing or not a number")?
            as f32;
        Ok(Self {
            id: id.to_owned(),
            extent,
            logical_height: int("logical_height")?,
            has_ceiling: flag("has_ceiling")?,
            ambient_light,
        })
    }
}

#[cfg(all(test, feature = "report"))]
mod tests {
    use super::*;

    #[test]
    fn a_dimension_type_is_read_from_its_data_file() {
        let text = r#"{"min_y":0,"height":256,"has_skylight":false,"logical_height":128,
            "has_ceiling":true,"ambient_light":0.1}"#;
        let t = DimensionType::from_json(DimensionType::THE_NETHER, text);
        assert_eq!(
            t.map(|t| (t.extent, t.logical_height, t.has_ceiling)),
            Ok((Dimension::NETHER, 128, true))
        );
        assert!(DimensionType::from_json("minecraft:x", "{}").is_err());
    }
}
