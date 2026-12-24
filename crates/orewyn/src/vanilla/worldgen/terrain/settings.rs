//! `NoiseGeneratorSettings`: everything of `worldgen/noise_settings` that the fill step needs,
//! so that no value of one dimension is written into the code.

use orewyn_shared::world::Dimension;
use serde_json::Value;

use super::Block;
use super::material::block;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::Algorithm;
use crate::vanilla::worldgen::state::Anchors;

/// One noise settings file.
#[derive(Clone, Debug)]
pub struct NoiseSettings {
    /// The lowest block Y that the noise fills.
    pub min_y: i32,
    /// The number of blocks that the noise fills.
    pub height: i32,
    /// The sea level.
    pub sea_level: i32,
    /// The fluid below the sea level.
    pub default_fluid: Block,
    /// The random algorithm (`legacy_random_source`).
    pub algorithm: Algorithm,
    /// The material rule: an ID, or a rule object.
    pub material_rule: Value,
    /// The noise router.
    pub router: Value,
    /// The aquifer functions; `None` where aquifers are off.
    pub aquifers: Option<Value>,
    /// The climate targets of the world spawn.
    pub spawn_target: Value,
}

impl NoiseSettings {
    /// Reads the JSON of a noise settings file.
    ///
    /// # Errors
    /// When a required key is missing or malformed.
    pub fn parse(json: &Value) -> Result<Self, DataError> {
        let bad = |what: &str| DataError::invalid(format!("noise settings: bad {what}"));
        let int = |v: &Value, what: &str| {
            v.as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(|| bad(what))
        };
        let algorithm = if json["legacy_random_source"]
            .as_bool()
            .ok_or_else(|| bad("legacy_random_source"))?
        {
            Algorithm::Legacy
        } else {
            Algorithm::Xoroshiro
        };
        if json["noise_router"].is_null() || json["material_rule"].is_null() {
            return Err(bad("noise_router or material_rule"));
        }
        Ok(Self {
            min_y: int(&json["noise"]["min_y"], "noise.min_y")?,
            height: int(&json["noise"]["height"], "noise.height")?,
            sea_level: int(&json["sea_level"], "sea_level")?,
            default_fluid: block(&json["default_fluid"])?,
            algorithm,
            material_rule: json["material_rule"].clone(),
            router: json["noise_router"].clone(),
            aquifers: json.get("aquifers").filter(|a| !a.is_null()).cloned(),
            spawn_target: json["spawn_target"].clone(),
        })
    }

    /// `VerticalAnchor.Context.from`: the heights that both the noise and the dimension allow.
    #[must_use]
    pub fn anchors(&self, dimension: Dimension) -> Anchors {
        Anchors {
            min_y: dimension.min_y.max(self.min_y),
            height: dimension.height.min(self.height),
            sea_level: self.sea_level,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use serde_json::json;

    use super::*;

    fn nether() -> Value {
        json!({
            "noise": {"min_y": 0, "height": 128},
            "sea_level": 32,
            "default_fluid": "minecraft:lava",
            "legacy_random_source": true,
            "material_rule": "minecraft:nether",
            "noise_router": {},
            "spawn_target": []
        })
    }

    #[test]
    fn every_value_of_a_dimension_comes_from_its_file() {
        let settings = NoiseSettings::parse(&nether()).unwrap();
        assert_eq!(settings.default_fluid, Block::new("minecraft:lava"));
        assert_eq!(settings.algorithm, Algorithm::Legacy);
        assert!(settings.aquifers.is_none());
        // The noise fills less than the dimension holds.
        let anchors = settings.anchors(Dimension::NETHER);
        assert_eq!(
            (anchors.min_y, anchors.height, anchors.sea_level),
            (0, 128, 32)
        );
    }

    #[test]
    fn a_missing_key_is_an_error_and_not_an_overworld_default() {
        for key in ["sea_level", "default_fluid", "legacy_random_source"] {
            let mut json = nether();
            json[key] = Value::Null;
            assert!(NoiseSettings::parse(&json).is_err(), "{key}");
        }
    }
}
