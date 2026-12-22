//! The islands of SkyBlock 2.1, drawn layer by layer from the bottom.
//!
//! In a layer each line is a row of blocks along x, and the lines go south (+z). The letters are
//! those of [`Block::of`]; a space is air. The shapes and chest contents follow the blueprints of
//! the Minecraft Wiki (<https://minecraft.wiki/w/Skyblock/Blueprints>).

use alloc::format;
use alloc::string::String;

use crate::chest::Stack;

/// The blocks that the islands use.
#[derive(Clone, Copy)]
pub enum Block {
    Dirt,
    Grass,
    Bedrock,
    Log,
    Leaves,
    Sand,
    Cactus,
    Glowstone,
    Obsidian,
    Portal,
    BrownMushroom,
    RedMushroom,
    Chest(&'static [Stack]),
}

impl Block {
    fn of(letter: char, chest: &'static [Stack]) -> Option<Self> {
        Some(match letter {
            'd' => Self::Dirt,
            'g' => Self::Grass,
            'B' => Self::Bedrock,
            'T' => Self::Log,
            'L' => Self::Leaves,
            's' => Self::Sand,
            'C' => Self::Cactus,
            'G' => Self::Glowstone,
            'O' => Self::Obsidian,
            'P' => Self::Portal,
            'm' => Self::BrownMushroom,
            'r' => Self::RedMushroom,
            'H' => Self::Chest(chest),
            _ => return None,
        })
    }

    /// The block state, with every property. `distance` is that of leaves to their trunk.
    pub fn state(self, distance: i32) -> String {
        let plain = match self {
            Self::Dirt => "dirt",
            Self::Grass => "grass_block[snowy=false]",
            Self::Bedrock => "bedrock",
            Self::Log => "oak_log[axis=y]",
            Self::Leaves => {
                return format!(
                    "minecraft:oak_leaves[distance={distance},persistent=false,waterlogged=false]"
                );
            }
            Self::Sand => "sand",
            Self::Cactus => "cactus[age=0]",
            Self::Glowstone => "glowstone",
            Self::Obsidian => "obsidian",
            Self::Portal => "nether_portal[axis=x]",
            Self::BrownMushroom => "brown_mushroom",
            Self::RedMushroom => "red_mushroom",
            // Every island is east of its chest, so the front faces the player.
            Self::Chest(_) => "chest[facing=east,type=single,waterlogged=false]",
        };
        format!("minecraft:{plain}")
    }

    pub fn blocks_motion(self) -> bool {
        !matches!(self, Self::Portal | Self::BrownMushroom | Self::RedMushroom)
    }

    pub fn is_leaves(self) -> bool {
        matches!(self, Self::Leaves)
    }
}

/// One island.
pub struct Island {
    /// The world position of the first letter of the first line of the lowest layer.
    origin: (i32, i32, i32),
    chest: &'static [Stack],
    layers: &'static [&'static [&'static str]],
}

impl Island {
    /// Every block of the island, with its world position.
    pub fn blocks(&self) -> impl Iterator<Item = (i32, i32, i32, Block)> + '_ {
        let (x0, y0, z0) = self.origin;
        (y0..).zip(self.layers).flat_map(move |(y, rows)| {
            (z0..).zip(*rows).flat_map(move |(z, row)| {
                (x0..)
                    .zip(row.chars())
                    .filter_map(move |(x, c)| Some((x, y, z, Block::of(c, self.chest)?)))
            })
        })
    }

    /// The `distance` of leaves at a position: the steps to the nearest log, at most 7. The
    /// canopies here have no gaps between a leaf and its trunk, so no search is needed. Leaves
    /// with a wrong distance would decay.
    pub fn leaf_distance(&self, x: i32, y: i32, z: i32) -> i32 {
        self.blocks()
            .filter(|(.., block)| matches!(block, Block::Log))
            .map(|(lx, ly, lz, _)| (x - lx).abs() + (y - ly).abs() + (z - lz).abs())
            .min()
            .map_or(7, |d| d.clamp(1, 7))
    }
}

/// Where a player stands on a new island: above the bedrock, or in front of the portal.
pub const SPAWN: (i32, i32, i32) = (0, 64, 0);

const MAIN_GROUND: &[&str] = &[
    "", "", "   ddd", "   ddd", "   ddd", "dddddd", "dddddd", "dddddd",
];
const TRUNK: &[&str] = &["", "", "     T"];

/// The L-shaped island with the tree and the starting chest.
const MAIN: Island = Island {
    origin: (-4, 61, -6),
    chest: &[("minecraft:lava_bucket", 1), ("minecraft:ice", 1)],
    layers: &[
        &[
            "", "", "   ddd", "   ddd", "   ddd", "dddddd", "ddddBd", "dddddd",
        ],
        MAIN_GROUND,
        &[
            "", "", "   ggd", "   ggg", "   ggg", "gggggg", "gggggg", "gggggg",
        ],
        &["", "", "     T", "", "", "", "H"],
        TRUNK,
        TRUNK,
        &["   LLLL", "   LLLLL", "   LLTLL", "   LLLLL", "    LLLL"],
        &["    LLL", "   LLLLL", "   LLTLL", "   LLLLL", "    LLL"],
        &["", "     L", "    LTL", "    LL"],
        &["", "     L", "    LLL", "     L"],
    ],
};

const SAND_LAYER: &[&str] = &["sss", "sss", "sss"];

/// The sand island, west of the main one.
// ponytail: the blueprints give no distance, so 64 blocks is a guess. Upgrade path: a setting.
const SAND: Island = Island {
    origin: (-68, 61, -1),
    chest: &[
        ("minecraft:obsidian", 10),
        ("minecraft:melon_slice", 1),
        ("minecraft:pumpkin_seeds", 1),
    ],
    layers: &[SAND_LAYER, SAND_LAYER, SAND_LAYER, &["C", " H"]],
};

const PORTAL_SIDES: &[&str] = &["OPPO"];
const NETHER_GROUND: &[&str] = &["", "GGG", "GGG", "GGG"];

/// The island of the Nether, with a lit portal.
const NETHER_ISLAND: Island = Island {
    origin: (-1, 61, -2),
    chest: &[
        ("minecraft:birch_sapling", 1),
        ("minecraft:sugar_cane", 1),
        ("minecraft:ice", 1),
    ],
    layers: &[
        NETHER_GROUND,
        NETHER_GROUND,
        &[" OO", "GGG", "GGG", "GGG"],
        &["OPPO", "Hm", "", "  r"],
        PORTAL_SIDES,
        PORTAL_SIDES,
        &[" OO"],
    ],
};

pub const OVERWORLD: [Island; 2] = [MAIN, SAND];
pub const NETHER: [Island; 1] = [NETHER_ISLAND];
