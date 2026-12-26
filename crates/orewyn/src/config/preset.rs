//! The `preset`, `biome` and `flat` keys of a world: vanilla's `level-type` and
//! `generator-settings`.

use orewyn_shared::world::Preset;
use orewyn_shared::world::preset::{DEFAULT_BIOME, Flat, FlatLayer, MAX_FLAT_HEIGHT};
use serde::{Deserialize, Serialize};

use crate::config::world_table::FLAT_GENERATOR;

/// The values of `preset`, as vanilla names them.
pub const PRESETS: [&str; 5] = [
    "normal",
    "flat",
    "large_biomes",
    "amplified",
    "single_biome_surface",
];

/// `[worlds."...".flat]`: the settings of `preset = "flat"`. A key that is left out keeps the
/// value of vanilla's `flat` preset.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FlatTable {
    /// The layers from the bottom up, each `namespace:block` or `count*namespace:block`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layers: Option<Vec<String>>,
    /// Whether the features of the biome are placed.
    pub features: bool,
    /// Whether lava lakes are placed.
    pub lakes: bool,
    /// The structure sets that may start, such as `minecraft:villages`. Missing: strongholds
    /// and villages. Empty: none.
    #[serde(rename = "structure-sets", skip_serializing_if = "Option::is_none")]
    pub structure_sets: Option<Vec<String>>,
}

/// The preset of a world with `generator`. The flat generator of the core has no other
/// preset than `flat`, which is what it gets without the key, and no key of vanilla's
/// decoration.
///
/// # Errors
/// Says which key is wrong, and how.
pub(crate) fn of_world(
    generator: &str,
    preset: &str,
    biome: &str,
    flat: Option<&FlatTable>,
) -> Result<Preset, String> {
    if generator != FLAT_GENERATOR {
        return parse(preset, biome, flat);
    }
    if !matches!(preset, "" | "flat") {
        return Err(format!(
            "`{FLAT_GENERATOR}` is flat; it has no `preset = \"{preset}\"`"
        ));
    }
    if flat.is_some_and(|t| t.features || t.lakes || t.structure_sets.is_some()) {
        return Err(format!(
            "`{FLAT_GENERATOR}` takes only `flat.layers`, not `features`, `lakes` or \
             `structure-sets`"
        ));
    }
    let mut made = parse("flat", biome, flat)?;
    if let Preset::Flat(settings) = &mut made {
        // Storage keeps the settings, so that vanilla places no structures here either.
        settings.structure_sets = Some(Vec::new());
    }
    Ok(made)
}

/// The preset that the keys of a world name.
///
/// # Errors
/// Says which key is wrong, and how.
pub(crate) fn parse(preset: &str, biome: &str, flat: Option<&FlatTable>) -> Result<Preset, String> {
    let takes_biome = matches!(preset, "flat" | "single_biome_surface");
    if !biome.is_empty() && !takes_biome {
        return Err("`biome` needs `preset = \"flat\"` or `\"single_biome_surface\"`".to_owned());
    }
    if flat.is_some() && preset != "flat" {
        return Err("a `flat` table needs `preset = \"flat\"`".to_owned());
    }
    let biome = if biome.is_empty() {
        DEFAULT_BIOME
    } else {
        biome
    };
    Ok(match preset {
        "" | "normal" => Preset::Normal,
        "large_biomes" => Preset::LargeBiomes,
        "amplified" => Preset::Amplified,
        "single_biome_surface" => Preset::SingleBiome(biome.to_owned()),
        "flat" => {
            let mut settings = Flat {
                biome: biome.to_owned(),
                ..Flat::default()
            };
            if let Some(table) = flat {
                apply(&mut settings, table)?;
            }
            Preset::Flat(Box::new(settings))
        }
        other => {
            return Err(format!(
                "`preset = \"{other}\"`; the presets are {}",
                PRESETS.join(", ")
            ));
        }
    })
}

fn apply(settings: &mut Flat, table: &FlatTable) -> Result<(), String> {
    if let Some(layers) = &table.layers {
        settings.layers = layers
            .iter()
            .map(|text| layer(text))
            .collect::<Result<_, _>>()?;
    }
    if settings.height() > MAX_FLAT_HEIGHT {
        return Err(format!(
            "the `flat.layers` are over {MAX_FLAT_HEIGHT} blocks high"
        ));
    }
    settings.features = table.features;
    settings.lakes = table.lakes;
    if let Some(sets) = &table.structure_sets {
        settings.structure_sets = Some(sets.clone());
    }
    Ok(())
}

fn layer(text: &str) -> Result<FlatLayer, String> {
    let (count, block) = text.split_once('*').unwrap_or(("1", text));
    let height = count.parse().ok().filter(|height| *height > 0);
    match height {
        Some(height) if !block.is_empty() => Ok(FlatLayer {
            block: block.to_owned(),
            height,
        }),
        _ => Err(format!(
            "`flat.layers` has `{text}`; a layer is `namespace:block` or `count*namespace:block`"
        )),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, reason = "a test")]
mod tests {
    use super::*;

    fn flat(layers: &[&str]) -> Result<Preset, String> {
        let table = FlatTable {
            layers: Some(layers.iter().map(|l| (*l).to_owned()).collect()),
            ..FlatTable::default()
        };
        parse("flat", "", Some(&table))
    }

    #[test]
    fn layers_are_read_from_the_bottom_up() {
        let Preset::Flat(found) = flat(&["minecraft:bedrock", "3*minecraft:sand"]).unwrap() else {
            panic!("not flat");
        };
        assert_eq!(found.height(), 4);
        assert_eq!(
            found.layers.get(1).map(|l| &*l.block),
            Some("minecraft:sand")
        );
        assert_eq!(found.structure_sets.unwrap().len(), 2);
    }

    #[test]
    fn no_layers_are_a_void() {
        let Ok(Preset::Flat(found)) = flat(&[]) else {
            panic!("not flat");
        };
        assert_eq!(found.height(), 0);
    }

    #[test]
    fn the_flat_generator_of_the_core_has_no_decoration() {
        let Ok(Preset::Flat(found)) = of_world(FLAT_GENERATOR, "", "minecraft:desert", None) else {
            panic!("not flat");
        };
        assert_eq!(found.biome, "minecraft:desert");
        assert_eq!(found.structure_sets, Some(Vec::new()));
        assert!(of_world(FLAT_GENERATOR, "amplified", "", None).is_err());
        let table = FlatTable {
            features: true,
            ..FlatTable::default()
        };
        assert!(of_world(FLAT_GENERATOR, "flat", "", Some(&table)).is_err());
    }

    #[test]
    fn bad_keys_are_refused() {
        for layers in [
            "0*minecraft:dirt",
            "x*minecraft:dirt",
            "2*",
            "385*minecraft:dirt",
        ] {
            assert!(flat(&[layers]).is_err(), "{layers}");
        }
        assert!(parse("debug", "", None).is_err());
        assert!(parse("normal", "minecraft:desert", None).is_err());
        assert!(parse("amplified", "", Some(&FlatTable::default())).is_err());
    }
}
