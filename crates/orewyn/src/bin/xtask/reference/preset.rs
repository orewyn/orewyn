//! `--preset <name>`: a world preset of the overworld, recorded into
//! `reference/preset_<name>/<set>/<seed>/`.

use anyhow::{Context, Result};

/// One preset as the server is told of it.
#[derive(Debug, PartialEq, Eq)]
pub struct Preset {
    /// The value of `--preset`.
    pub name: &'static str,
    /// The `server.properties` lines that make the world.
    pub properties: &'static str,
}

const ALL: [Preset; 5] = [
    Preset {
        name: "flat",
        properties: "level-type=minecraft:flat\n",
    },
    // Settings of its own: features, lava lakes and another surface height.
    Preset {
        name: "flat_features",
        properties: concat!(
            "level-type=minecraft:flat\n",
            r#"generator-settings={"biome":"minecraft:plains","features":true,"lakes":true,"#,
            r#""layers":[{"block":"minecraft:bedrock","height":1},"#,
            r#"{"block":"minecraft:stone","height":60},{"block":"minecraft:dirt","height":3},"#,
            r#"{"block":"minecraft:grass_block","height":1}],"#,
            r#""structure_overrides":["minecraft:villages"]}"#,
            "\n",
        ),
    },
    Preset {
        name: "large_biomes",
        properties: "level-type=minecraft:large_biomes\n",
    },
    Preset {
        name: "amplified",
        properties: "level-type=minecraft:amplified\n",
    },
    Preset {
        name: "single_biome_surface",
        properties: "level-type=minecraft:single_biome_surface\n",
    },
];

/// The preset of `--preset`; `None` without the flag.
pub fn parse(name: Option<&str>) -> Result<Option<&'static Preset>> {
    name.map(|name| {
        ALL.iter().find(|p| p.name == name).with_context(|| {
            let known = ALL.map(|p| p.name).join(", ");
            format!("unknown preset {name:?}: {known}")
        })
    })
    .transpose()
}
