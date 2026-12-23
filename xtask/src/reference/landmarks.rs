//! The structures that the `structures` sets record besides the common chunks, which hold
//! almost none: the nearest to the origin of each kind whose blocks orewyn builds, for each
//! dimension and seed. A new kind adds its positions here.

mod scattered;

use super::plan::Batch;

/// How far around its start chunk a structure is recorded.
const RADIUS: i32 = 4;

/// The start chunks by seed: the villages (plains, desert, savanna, snowy, taiga), the pillager
/// outpost, the ancient city, the trail ruins, the trial chambers, the stronghold, the
/// mineshaft, the ocean monument, the cold and warm ocean ruins, the shipwreck, the beached
/// shipwreck and the buried treasure, as `WorldStructures::nearest` finds them.
const STARTS: [(i64, [(i32, i32); 17]); 3] = [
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
            (110, -85),
            (7, 5),
            (-109, 91),
            (11, 10),
            (-143, 91),
            (47, 25),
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
            (-26, 81),
            (-69, 69),
            (-50, -12),
            (37, -39),
            (-42, -21),
            (-55, 11),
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
            (39, -19),
            (-11, -30),
            (67, 3),
            (4, -16),
            (85, 51),
            (27, 4),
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

/// How far around its start chunk a Nether complex is recorded: a fortress reaches 112 blocks.
const NETHER_RADIUS: i32 = 6;

/// The start chunks of the Nether by seed: the fortress, the bastion remnant, the nether
/// fossil and the ruined portal nearest to the origin.
const NETHER_STARTS: [(i64, [(i32, i32); 4]); 3] = [
    (12_345, [(7, 42), (12, 20), (-22, 6), (1, 0)]),
    (-7_788_990_011, [(-21, -10), (4, 21), (-6, -2), (-17, 0)]),
    (424_242_424_242, [(-22, -17), (11, 5), (4, -4), (18, 9)]),
];

/// A camp is small, so less is recorded around it.
const CAMP_RADIUS: i32 = 2;

/// One abandoned camp of each of the 18 kinds, on the seed whose nearest one is closest to
/// the origin, in the order of the structure set.
const CAMPS: [(i64, &[(i32, i32)]); 3] = [
    (
        12_345,
        &[
            (-343, -17),
            (-201, -121),
            (41, 45),
            (-11, 130),
            (39, -28),
            (-290, -290),
        ],
    ),
    (-7_788_990_011, &[(195, 4), (-34, 12), (53, -13), (-20, 47)]),
    (
        424_242_424_242,
        &[
            (44, 50),
            (10, -51),
            (21, -106),
            (-100, -63),
            (21, 22),
            (-120, 42),
            (-93, 102),
            (-13, 80),
        ],
    ),
];

/// Not a structure: a mangrove swamp, whose trees `anvil_mangrove_parity` compares in whole.
const MANGROVE_SWAMP: [(i64, (i32, i32)); 1] = [(424_242_424_242, (321, -284))];
const MANGROVE_RADIUS: i32 = 2;

/// The batches around the structures of `seed` in a dimension; none for a seed that is not
/// listed.
pub fn batches(dimension: &str, seed: i64) -> Vec<Batch> {
    match dimension {
        "minecraft:overworld" => {
            let mut out = around(&STARTS, seed, RADIUS);
            out.extend(around_one(&MANSIONS, seed, WIDE_RADIUS));
            out.extend(scattered::batches(seed));
            out.extend(around_each(&CAMPS, seed, CAMP_RADIUS));
            // Last, so that the chunks above are generated as they were before it was added.
            out.extend(around_one(&MANGROVE_SWAMP, seed, MANGROVE_RADIUS));
            out
        }
        "minecraft:the_nether" => around(&NETHER_STARTS, seed, NETHER_RADIUS),
        "minecraft:the_end" => around_one(&END_CITIES, seed, WIDE_RADIUS),
        _ => Vec::new(),
    }
}

fn square((x, z): (i32, i32), radius: i32) -> Batch {
    Batch {
        min: (x - radius, z - radius),
        max: (x + radius, z + radius),
    }
}

fn around_one(table: &[(i64, (i32, i32))], seed: i64, radius: i32) -> Vec<Batch> {
    table
        .iter()
        .filter(|(listed, _)| *listed == seed)
        .map(|&(_, at)| square(at, radius))
        .collect()
}

fn around<const N: usize>(table: &[(i64, [(i32, i32); N])], seed: i64, radius: i32) -> Vec<Batch> {
    table
        .iter()
        .filter(|(listed, _)| *listed == seed)
        .flat_map(|(_, starts)| starts)
        .map(|&at| square(at, radius))
        .collect()
}

fn around_each(table: &[(i64, &[(i32, i32)])], seed: i64, radius: i32) -> Vec<Batch> {
    table
        .iter()
        .filter(|(listed, _)| *listed == seed)
        .flat_map(|(_, starts)| starts.iter())
        .map(|&at| square(at, radius))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::plan::SEEDS;
    use super::batches;

    #[test]
    fn every_reference_seed_has_its_structures() {
        // Seventeen starts, a mansion, ten small structures, the camps of the seed and one
        // mangrove swamp.
        let counts = SEEDS.map(|seed| batches("minecraft:overworld", seed).len());
        assert_eq!(counts, [28 + 6, 28 + 4, 28 + 8 + 1]);
        for seed in SEEDS {
            assert_eq!(
                batches("minecraft:the_nether", seed).len(),
                4,
                "seed {seed}"
            );
            assert_eq!(batches("minecraft:the_end", seed).len(), 1, "seed {seed}");
        }
        assert!(batches("minecraft:overworld", 1).is_empty());
    }
}
