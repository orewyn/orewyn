//! The overworld generator of `world_gen_settings.dat`, as a [`Preset`].

use crate::protocol::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::Preset;
use orewyn_shared::world::preset::{DEFAULT_BIOME, Flat, FlatLayer, MAX_FLAT_HEIGHT};

/// The preset of an overworld `generator` compound; `None` for one that orewyn does not
/// generate, such as a debug world or a generator of a data pack.
pub(super) fn read(generator: &NbtCompound) -> Option<Preset> {
    match text(generator, "type")? {
        "minecraft:flat" => flat(compound(generator, "settings")?).map(|f| Preset::Flat(f.into())),
        "minecraft:noise" => noise(generator),
        _ => None,
    }
}

fn noise(generator: &NbtCompound) -> Option<Preset> {
    let source = compound(generator, "biome_source")?;
    let settings = text(generator, "settings")?;
    match text(source, "type")? {
        "minecraft:fixed" if settings == "minecraft:overworld" => {
            Some(Preset::SingleBiome(text(source, "biome")?.to_owned()))
        }
        "minecraft:multi_noise" if text(source, "preset") == Some("minecraft:overworld") => {
            match settings {
                "minecraft:overworld" => Some(Preset::Normal),
                "minecraft:large_biomes" => Some(Preset::LargeBiomes),
                "minecraft:amplified" => Some(Preset::Amplified),
                _ => None,
            }
        }
        _ => None,
    }
}

fn flat(settings: &NbtCompound) -> Option<Flat> {
    let layers = match settings.get("layers")? {
        Nbt::List(list) => list
            .items()
            .iter()
            .map(|layer| {
                let layer = layer.as_compound()?;
                Some(FlatLayer {
                    block: text(layer, "block")?.to_owned(),
                    height: match layer.get("height")? {
                        Nbt::Byte(v) => u32::try_from(*v).ok()?,
                        Nbt::Int(v) => u32::try_from(*v).ok()?,
                        _ => return None,
                    },
                })
            })
            .collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    let structure_sets = match settings.get("structure_overrides") {
        None => None,
        Some(Nbt::String(one)) if !one.starts_with('#') => Some(vec![one.clone()]),
        Some(Nbt::List(list)) => Some(
            list.items()
                .iter()
                .map(|s| s.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()?,
        ),
        Some(_) => return None,
    };
    let flag = |key| matches!(settings.get(key), Some(Nbt::Byte(v)) if *v != 0);
    let found = Flat {
        layers,
        biome: text(settings, "biome").unwrap_or(DEFAULT_BIOME).to_owned(),
        features: flag("features"),
        lakes: flag("lakes"),
        structure_sets,
    };
    (found.height() <= MAX_FLAT_HEIGHT).then_some(found)
}

/// The `generator` compound of the overworld for `preset`.
pub(super) fn write(preset: &Preset) -> NbtCompound {
    let string = |s: &str| Nbt::String(s.to_owned());
    if let Preset::Flat(flat) = preset {
        let layers = flat.layers.iter().map(|l| {
            Nbt::Compound(
                NbtCompound::new()
                    .with("block", string(&l.block))
                    .with("height", Nbt::Int(i32::try_from(l.height).unwrap_or(0))),
            )
        });
        let mut settings = NbtCompound::new()
            .with("biome", string(&flat.biome))
            .with("features", Nbt::Byte(flat.features.into()))
            .with("lakes", Nbt::Byte(flat.lakes.into()))
            .with("layers", list(layers.collect()));
        if let Some(sets) = &flat.structure_sets {
            let sets = sets.iter().map(|s| string(s)).collect();
            settings.insert("structure_overrides", list(sets));
        }
        return NbtCompound::new()
            .with("settings", Nbt::Compound(settings))
            .with("type", string("minecraft:flat"));
    }
    let (settings, biome) = match preset {
        Preset::LargeBiomes => ("large_biomes", None),
        Preset::Amplified => ("amplified", None),
        Preset::SingleBiome(biome) => ("overworld", Some(biome)),
        Preset::Normal | Preset::Flat(_) => ("overworld", None),
    };
    let source = match biome {
        Some(biome) => NbtCompound::new()
            .with("biome", string(biome))
            .with("type", string("minecraft:fixed")),
        None => NbtCompound::new()
            .with("preset", string("minecraft:overworld"))
            .with("type", string("minecraft:multi_noise")),
    };
    NbtCompound::new()
        .with("settings", string(&format!("minecraft:{settings}")))
        .with("biome_source", Nbt::Compound(source))
        .with("type", string("minecraft:noise"))
}

/// A list of tags that are all made alike.
fn list(items: Vec<Nbt>) -> Nbt {
    Nbt::List(NbtList::new(items).unwrap_or_default())
}

fn compound<'a>(of: &'a NbtCompound, key: &str) -> Option<&'a NbtCompound> {
    of.get(key).and_then(Nbt::as_compound)
}

fn text<'a>(of: &'a NbtCompound, key: &str) -> Option<&'a str> {
    of.get(key).and_then(Nbt::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_reads_back_as_it_is_written() {
        let flat = Flat {
            structure_sets: None,
            features: true,
            ..Flat::default()
        };
        for preset in [
            Preset::Normal,
            Preset::LargeBiomes,
            Preset::Amplified,
            Preset::SingleBiome("minecraft:desert".to_owned()),
            Preset::Flat(Box::new(Flat::default())),
            Preset::Flat(Box::new(flat)),
        ] {
            assert_eq!(read(&write(&preset)), Some(preset));
        }
    }

    #[test]
    fn a_generator_that_orewyn_does_not_make_is_no_preset() {
        let debug = NbtCompound::new().with("type", Nbt::String("minecraft:debug".into()));
        assert_eq!(read(&debug), None);
    }
}
