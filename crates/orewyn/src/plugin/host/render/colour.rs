//! One colour for each block, chosen by its name. The colours are orewyn's own: no texture or
//! colour table of Mojang's is used
//! ([ADR-0011](../../../../docs/adr/ADR-0011-vanilla-data-not-committed.md)).

use orewyn_shared::world::BlockRegistry;

/// How a ray treats a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Paint {
    /// It passes: air, and things too thin to fill their block.
    Clear,
    /// It passes and takes this much (of 256) of the colour.
    Tint([u8; 3], u16),
    /// It ends here.
    Solid([u8; 3]),
}

/// Names that are drawn as nothing: whole names, or endings that begin with `_`.
const CLEAR: &[&str] = &[
    "air",
    "cave_air",
    "void_air",
    "barrier",
    "light",
    "structure_void",
    "short_grass",
    "tall_grass",
    "fern",
    "large_fern",
    "dead_bush",
    "seagrass",
    "tall_seagrass",
    "torch",
    "wall_torch",
    "redstone_wire",
    "tripwire",
    "string",
    "lever",
    "ladder",
    "vine",
    "cobweb",
    "_torch",
    "_button",
    "_rail",
    "rail",
    "_sapling",
    "_tulip",
    "dandelion",
    "poppy",
];

/// Parts of a name and their colour. The first that the name contains wins, so the more
/// special stand first.
const COLOURS: &[(&str, [u8; 3])] = &[
    ("grass_block", [110, 160, 70]),
    ("redstone", [170, 35, 25]),
    ("glowstone", [240, 200, 110]),
    ("lantern", [250, 190, 100]),
    ("lava", [230, 110, 20]),
    ("fire", [245, 140, 30]),
    ("snow", [240, 245, 250]),
    ("ice", [160, 195, 250]),
    ("netherrack", [110, 45, 45]),
    ("nether", [65, 30, 35]),
    ("end_stone", [220, 222, 165]),
    ("purpur", [170, 125, 170]),
    ("obsidian", [30, 20, 45]),
    ("bedrock", [60, 60, 60]),
    ("deepslate", [75, 75, 82]),
    ("blackstone", [45, 40, 48]),
    ("basalt", [80, 80, 86]),
    ("sandstone", [215, 200, 150]),
    ("sand", [220, 207, 160]),
    ("gravel", [135, 128, 125]),
    ("clay", [160, 165, 178]),
    ("mud", [70, 60, 62]),
    ("farmland", [120, 85, 55]),
    ("dirt", [134, 96, 67]),
    ("podzol", [100, 70, 35]),
    ("mycelium", [112, 100, 105]),
    ("moss", [90, 120, 45]),
    ("leaves", [60, 110, 45]),
    ("white", [222, 226, 228]),
    ("light_gray", [150, 150, 145]),
    ("gray", [70, 75, 80]),
    ("black", [28, 28, 32]),
    ("brown", [115, 75, 45]),
    ("red", [160, 45, 40]),
    ("orange", [230, 120, 30]),
    ("yellow", [240, 195, 45]),
    ("lime", [110, 185, 35]),
    ("green", [85, 110, 40]),
    ("cyan", [30, 130, 140]),
    ("light_blue", [70, 165, 215]),
    ("blue", [50, 65, 155]),
    ("purple", [120, 50, 170]),
    ("magenta", [185, 70, 175]),
    ("pink", [235, 140, 170]),
    ("birch", [195, 175, 120]),
    ("spruce", [115, 85, 50]),
    ("jungle", [160, 115, 80]),
    ("acacia", [170, 90, 50]),
    ("dark_oak", [65, 45, 25]),
    ("cherry", [225, 180, 175]),
    ("crimson", [105, 45, 70]),
    ("warped", [45, 105, 100]),
    ("oak", [165, 130, 80]),
    ("bamboo", [195, 175, 80]),
    ("chest", [165, 120, 45]),
    ("brick", [150, 95, 80]),
    ("quartz", [235, 230, 222]),
    ("prismarine", [100, 160, 150]),
    ("copper", [190, 110, 80]),
    ("gold", [245, 210, 65]),
    ("iron", [215, 215, 215]),
    ("diamond", [100, 220, 215]),
    ("emerald", [50, 200, 100]),
    ("lapis", [40, 75, 160]),
    ("coal", [45, 45, 45]),
    ("stone", [128, 128, 128]),
];

/// What a block that no part matches is drawn in.
const OTHER: [u8; 3] = [140, 130, 120];
const WATER: [u8; 3] = [50, 100, 220];
const GLASS: [u8; 3] = [200, 225, 235];

/// The paint of a block named `name`.
pub(super) fn paint(name: &str) -> Paint {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let clear = |c: &&str| name == *c || (c.starts_with('_') && name.ends_with(*c));
    if CLEAR.iter().any(clear) {
        return Paint::Clear;
    }
    if name == "water" || name == "bubble_column" {
        return Paint::Tint(WATER, 140);
    }
    let colour = COLOURS
        .iter()
        .find(|(part, _)| name.contains(part))
        .map_or(OTHER, |(_, c)| *c);
    if name.contains("glass") {
        let dyed = if colour == OTHER { GLASS } else { colour };
        return Paint::Tint(dyed, 70);
    }
    Paint::Solid(colour)
}

/// The paint of every block state, by ID.
pub(super) struct Paints(Vec<Paint>);

impl Paints {
    pub(super) fn of(registry: &BlockRegistry) -> Self {
        Self(
            (0..)
                .map_while(|id| registry.block_name(id))
                .map(paint)
                .collect(),
        )
    }

    pub(super) fn get(&self, state: u32) -> Paint {
        usize::try_from(state)
            .ok()
            .and_then(|i| self.0.get(i))
            .copied()
            .unwrap_or(Paint::Clear)
    }

    /// Paints for a test, by state ID.
    #[cfg(test)]
    pub(super) fn from_names(names: &[&str]) -> Self {
        Self(names.iter().map(|n| paint(n)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::{Paint, paint};

    #[test]
    fn the_name_of_a_block_picks_its_paint() {
        assert_eq!(paint("minecraft:cave_air"), Paint::Clear);
        assert_eq!(paint("minecraft:soul_torch"), Paint::Clear);
        assert_eq!(paint("minecraft:water"), Paint::Tint([50, 100, 220], 140));
        assert_eq!(paint("minecraft:glass"), Paint::Tint([200, 225, 235], 70));
        assert_eq!(paint("minecraft:sandstone"), Paint::Solid([215, 200, 150]));
        assert_eq!(
            paint("minecraft:light_gray_wool"),
            Paint::Solid([150, 150, 145])
        );
        assert_eq!(paint("minecraft:sea_pickle"), Paint::Solid([140, 130, 120]));
    }
}
