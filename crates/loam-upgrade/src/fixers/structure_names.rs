//! The old structure names of 1.18 and the configured structures they became.

/// What an old name becomes.
pub(super) struct Conversion {
    /// The name when no biome decides.
    pub(super) fallback: &'static str,
    /// The names that the biomes around can choose instead.
    pub(super) by_biome: &'static [(&'static str, &'static [&'static str])],
}

const MINESHAFT: &[(&str, &[&str])] = &[(
    "minecraft:mineshaft_mesa",
    &[
        "minecraft:badlands",
        "minecraft:eroded_badlands",
        "minecraft:wooded_badlands",
    ],
)];

const SHIPWRECK: &[(&str, &[&str])] = &[(
    "minecraft:shipwreck_beached",
    &["minecraft:beach", "minecraft:snowy_beach"],
)];

const OCEAN_RUIN: &[(&str, &[&str])] = &[(
    "minecraft:ocean_ruin_warm",
    &[
        "minecraft:warm_ocean",
        "minecraft:lukewarm_ocean",
        "minecraft:deep_lukewarm_ocean",
    ],
)];

const VILLAGE: &[(&str, &[&str])] = &[
    ("minecraft:village_desert", &["minecraft:desert"]),
    ("minecraft:village_savanna", &["minecraft:savanna"]),
    ("minecraft:village_snowy", &["minecraft:snowy_plains"]),
    ("minecraft:village_taiga", &["minecraft:taiga"]),
];

const RUINED_PORTAL: &[(&str, &[&str])] = &[
    ("minecraft:ruined_portal_desert", &["minecraft:desert"]),
    (
        "minecraft:ruined_portal_mountain",
        &[
            "minecraft:badlands",
            "minecraft:eroded_badlands",
            "minecraft:wooded_badlands",
            "minecraft:windswept_hills",
            "minecraft:windswept_forest",
            "minecraft:windswept_gravelly_hills",
            "minecraft:savanna_plateau",
            "minecraft:windswept_savanna",
            "minecraft:stony_shore",
            "minecraft:meadow",
            "minecraft:frozen_peaks",
            "minecraft:jagged_peaks",
            "minecraft:stony_peaks",
            "minecraft:snowy_slopes",
        ],
    ),
    (
        "minecraft:ruined_portal_jungle",
        &[
            "minecraft:bamboo_jungle",
            "minecraft:jungle",
            "minecraft:sparse_jungle",
        ],
    ),
    (
        "minecraft:ruined_portal_ocean",
        &[
            "minecraft:deep_frozen_ocean",
            "minecraft:deep_cold_ocean",
            "minecraft:deep_ocean",
            "minecraft:deep_lukewarm_ocean",
            "minecraft:frozen_ocean",
            "minecraft:ocean",
            "minecraft:cold_ocean",
            "minecraft:lukewarm_ocean",
            "minecraft:warm_ocean",
        ],
    ),
];

/// The conversion of the old name `old`, lower case.
pub(super) fn conversion(old: &str) -> Option<Conversion> {
    let (fallback, by_biome): (_, &[_]) = match old {
        "mineshaft" => ("minecraft:mineshaft", MINESHAFT),
        "shipwreck" => ("minecraft:shipwreck", SHIPWRECK),
        "ocean_ruin" => ("minecraft:ocean_ruin_cold", OCEAN_RUIN),
        "village" => ("minecraft:village_plains", VILLAGE),
        "ruined_portal" => ("minecraft:ruined_portal", RUINED_PORTAL),
        "pillager_outpost" => ("minecraft:pillager_outpost", &[]),
        "mansion" => ("minecraft:mansion", &[]),
        "jungle_pyramid" => ("minecraft:jungle_pyramid", &[]),
        "desert_pyramid" => ("minecraft:desert_pyramid", &[]),
        "igloo" => ("minecraft:igloo", &[]),
        "swamp_hut" => ("minecraft:swamp_hut", &[]),
        "stronghold" => ("minecraft:stronghold", &[]),
        "monument" => ("minecraft:monument", &[]),
        "fortress" => ("minecraft:fortress", &[]),
        "endcity" => ("minecraft:end_city", &[]),
        "buried_treasure" => ("minecraft:buried_treasure", &[]),
        "nether_fossil" => ("minecraft:nether_fossil", &[]),
        "bastion_remnant" => ("minecraft:bastion_remnant", &[]),
        _ => return None,
    };
    Some(Conversion { fallback, by_biome })
}
