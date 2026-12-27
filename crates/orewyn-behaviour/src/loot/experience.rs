//! The experience of blocks. Vanilla states it in the code of its blocks, not in data.

use orewyn_shared::world::loot::BlockExperience;

/// From `least` to `most` points, which silk touch takes.
const fn between(least: u32, most: u32) -> BlockExperience {
    BlockExperience {
        least,
        spread: [most - least + 1, 1],
        enchantable: true,
        player_only: false,
    }
}

/// What the block with these properties gives, if anything.
pub(super) fn of(block: &str, properties: &[(&str, &str)]) -> Option<BlockExperience> {
    let name = block.strip_prefix("minecraft:")?;
    let ore = name.strip_prefix("deepslate_").unwrap_or(name);
    Some(match ore {
        "coal_ore" => between(0, 2),
        "nether_gold_ore" => between(0, 1),
        "lapis_ore" | "nether_quartz_ore" => between(2, 5),
        "diamond_ore" | "emerald_ore" => between(3, 7),
        "redstone_ore" => between(1, 5),
        "sculk" => between(1, 1),
        "sculk_sensor" | "calibrated_sculk_sensor" | "sculk_catalyst" | "sculk_shrieker" => {
            between(5, 5)
        }
        "spawner" => BlockExperience {
            least: 15,
            spread: [15, 15],
            enchantable: false,
            player_only: false,
        },
        // Only a heart that grew with its world, not one that a player placed.
        "creaking_heart" if properties.contains(&("natural", "true")) => BlockExperience {
            enchantable: false,
            player_only: true,
            ..between(20, 24)
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ores_and_hearts_give_what_vanilla_gives() {
        let range = |block: &str, props: &[(&str, &str)]| {
            of(block, props).map(|e| (e.least, e.least + e.spread[0] + e.spread[1] - 2))
        };
        assert_eq!(range("minecraft:deepslate_diamond_ore", &[]), Some((3, 7)));
        assert_eq!(range("minecraft:spawner", &[]), Some((15, 43)));
        assert_eq!(range("minecraft:iron_ore", &[]), None);
        let natural = [("natural", "true")];
        assert_eq!(range("minecraft:creaking_heart", &natural), Some((20, 24)));
        assert_eq!(range("minecraft:creaking_heart", &[]), None);
    }
}
