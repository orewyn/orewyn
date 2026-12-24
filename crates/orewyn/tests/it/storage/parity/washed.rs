//! What a flowing fluid does to a chunk after generation.

use orewyn_shared::world::{Chunk, ChunkPos};

use super::Case;

/// The blocks without collision that generation places and a fluid breaks when it flows in.
const WASHABLE: [&str; 11] = [
    "minecraft:short_grass",
    "minecraft:tall_grass",
    "minecraft:fern",
    "minecraft:leaf_litter",
    "minecraft:wildflowers",
    "minecraft:moss_carpet",
    "minecraft:gray_carpet",
    "minecraft:azalea",
    "minecraft:flowering_azalea",
    "minecraft:cave_vines",
    "minecraft:cave_vines_plant",
];

/// Whether the recorded water source at `at` can be one that a flow made: two or more sources
/// beside a block make it one. A neighbour in another chunk cannot be read, so it counts.
fn formed(want: &Chunk, pos: ChunkPos, [x, y, z]: [i32; 3]) -> bool {
    let source = want.block(x, y, z);
    let sources = [[1, 0], [-1, 0], [0, 1], [0, -1]]
        .iter()
        .filter(|[dx, dz]| {
            let (x, z) = (x + dx, z + dz);
            (x >> 4, z >> 4) != (pos.x, pos.z) || want.block(x, y, z) == source
        })
        .count();
    sources >= 2
}

impl Case {
    /// Whether the difference at `at` is the work of a flow: the fluid of a neighbour (or of a
    /// waterlogged one) in air,
    /// a flow, or a source that flows made, where a plant
    /// stood, or what was left of a plant whose lower block it took.
    /// `ticked` holds the differences already known to be such work.
    pub(super) fn washed(
        &self,
        want: &Chunk,
        pos: ChunkPos,
        at @ [x, y, z]: [i32; 3],
        got: &impl Fn([i32; 3]) -> Option<u32>,
        ticked: &[[i32; 3]],
    ) -> bool {
        let recorded = want.block(x, y, z).unwrap();
        let (theirs, mine) = (self.name_of(recorded), self.name_of(got(at).unwrap()));
        let broke_above = ticked.contains(&[x, y - 1, z])
            && match mine {
                "minecraft:tall_grass" => theirs == "minecraft:air",
                "minecraft:cave_vines_plant" => theirs == "minecraft:cave_vines",
                _ => false,
            };
        let flowed = matches!(theirs, "minecraft:water" | "minecraft:lava")
            && (matches!(mine, "minecraft:air" | "minecraft:cave_air")
                || WASHABLE.contains(&mine) && (self.flows(recorded) || formed(want, pos, at)));
        let logged = theirs == mine && self.waterlogged_by_flow(recorded, got(at).unwrap());
        let beside = |fluid: &str| {
            [
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ]
            .iter()
            .any(|[dx, dy, dz]| {
                let next = [x + dx, y + dy, z + dz];
                // A neighbour in another chunk cannot be checked: the fluid may have flowed
                // in from there.
                (next[0] >> 4, next[2] >> 4) != (pos.x, pos.z)
                    || got(next).is_some_and(|b| {
                        self.name_of(b) == fluid
                            || fluid == "minecraft:water" && self.holds_water(b)
                    })
                    || ticked.contains(&next)
            })
        };
        broke_above || flowed && beside(theirs) || logged && beside("minecraft:water")
    }

    /// Whether `recorded` is `mine` with water in it, as a flow leaves a block that holds it.
    fn waterlogged_by_flow(&self, recorded: u32, mine: u32) -> bool {
        let blocks = &self.codec.registries.blocks;
        let (Some(theirs), Some(mine)) = (blocks.state(recorded), blocks.state(mine)) else {
            return false;
        };
        theirs.block == mine.block
            && theirs
                .pairs()
                .zip(mine.pairs())
                .all(|((k, a), (_, b))| a == b || k == "waterlogged" && a == "true" && b == "false")
            && theirs != mine
    }

    /// Whether a block holds a water source, which flows out of it.
    fn holds_water(&self, state: u32) -> bool {
        self.codec
            .registries
            .blocks
            .state(state)
            .is_some_and(|s| s.pairs().any(|(k, v)| k == "waterlogged" && v == "true"))
    }

    /// Whether a fluid state is flowing or falling rather than a source.
    fn flows(&self, state: u32) -> bool {
        self.codec
            .registries
            .blocks
            .state(state)
            .is_some_and(|s| s.pairs().any(|(k, v)| k == "level" && v != "0"))
    }
}
