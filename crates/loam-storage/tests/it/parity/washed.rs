//! What a flowing fluid does to a chunk after generation.

use loam_world::{Chunk, ChunkPos};

use super::Case;

/// The blocks without collision that generation places and a fluid breaks when it flows in.
const WASHABLE: [&str; 9] = [
    "minecraft:short_grass",
    "minecraft:tall_grass",
    "minecraft:fern",
    "minecraft:wildflowers",
    "minecraft:moss_carpet",
    "minecraft:azalea",
    "minecraft:flowering_azalea",
    "minecraft:cave_vines",
    "minecraft:cave_vines_plant",
];

impl Case {
    /// Whether the difference at `at` is the work of a flow: the fluid of a neighbour in air,
    /// flowing fluid where a plant stood, or what was left of a plant whose lower block it took.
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
                || WASHABLE.contains(&mine) && self.flows(recorded));
        broke_above
            || flowed
                && [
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
                        || got(next).is_some_and(|b| self.name_of(b) == theirs)
                        || ticked.contains(&next)
                })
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
