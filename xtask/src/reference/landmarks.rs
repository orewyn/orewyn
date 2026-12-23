//! The structures that the `structures` set records besides the common chunks, which hold almost
//! none: one near the origin of each kind whose blocks Loam builds, for each seed. A new kind adds its positions here.

use super::plan::Batch;

/// How far around its start chunk a structure is recorded.
const RADIUS: i32 = 4;

/// The start chunks by seed: the villages (plains, desert, savanna, snowy, taiga), the pillager
/// outpost, the ancient city, the trail ruins, the trial chambers, the stronghold and the
/// mineshaft, as `WorldStructures::nearest` finds them.
const STARTS: [(i64, [(i32, i32); 11]); 3] = [
    (
        12_345,
        [
            (10, 55),
            (-146, 37),
            (-66, -98),
            (91, 75),
            (75, -23),
            (17, -60),
            (-18, -18),
            (9, 87),
            (0, 14),
            (-35, -103),
            (-4, 1),
        ],
    ),
    (
        -7_788_990_011,
        [
            (-28, -15),
            (137, 104),
            (36, -18),
            (36, -219),
            (-9, 170),
            (38, 5),
            (73, 85),
            (-24, -48),
            (10, 1),
            (33, 91),
            (-1, 1),
        ],
    ),
    (
        424_242_424_242,
        [
            (-45, -51),
            (-159, 223),
            (116, 85),
            (-150, -20),
            (-89, -45),
            (-12, -48),
            (9, -167),
            (-86, -57),
            (2, 16),
            (31, 127),
            (-2, 3),
        ],
    ),
];

/// The start chunks of the woodland mansions, which are larger than the structures above.
const MANSIONS: [(i64, (i32, i32)); 3] = [
    (12_345, (291, 441)),
    (-7_788_990_011, (263, -276)),
    (424_242_424_242, (-110, 110)),
];

/// The start chunks of the end cities, in the End: the one of the second seed has a ship.
const END_CITIES: [(i64, (i32, i32)); 3] = [
    (12_345, (62, 24)),
    (-7_788_990_011, (147, 182)),
    (424_242_424_242, (-57, -35)),
];

/// How far around the start of a mansion or an end city is recorded; one `forceload` command
/// takes at most 16 by 16 chunks.
const WIDE_RADIUS: i32 = 7;

fn square((x, z): (i32, i32), radius: i32) -> Batch {
    Batch {
        min: (x - radius, z - radius),
        max: (x + radius, z + radius),
    }
}

/// The batches around the structures of `seed` in the dimension `id`; none for a seed that is
/// not listed.
pub fn batches(seed: i64, id: &str) -> Vec<Batch> {
    let wide = |list: &[(i64, (i32, i32))]| {
        let listed = list.iter().filter(move |(s, _)| *s == seed);
        listed
            .map(|&(_, at)| square(at, WIDE_RADIUS))
            .collect::<Vec<_>>()
    };
    match id {
        "minecraft:overworld" => {
            let listed = STARTS.iter().filter(|(listed, _)| *listed == seed);
            let mut out: Vec<Batch> = listed
                .flat_map(|(_, starts)| starts)
                .map(|&at| square(at, RADIUS))
                .collect();
            out.extend(wide(&MANSIONS));
            out
        }
        "minecraft:the_end" => wide(&END_CITIES),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::plan::SEEDS;
    use super::batches;

    #[test]
    fn every_reference_seed_has_its_structures() {
        for seed in SEEDS {
            assert_eq!(
                batches(seed, "minecraft:overworld").len(),
                12,
                "seed {seed}"
            );
            assert_eq!(batches(seed, "minecraft:the_end").len(), 1, "seed {seed}");
        }
        assert!(batches(1, "minecraft:overworld").is_empty());
    }
}
