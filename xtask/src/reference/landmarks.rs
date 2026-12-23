//! The structures that the `structures` set of the overworld records besides the common chunks,
//! which hold almost none: the nearest to the origin of each kind whose blocks Loam builds, for
//! each seed. A new kind adds its positions here.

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

/// The batches around the structures of `seed`; none for a seed that is not listed.
pub fn batches(seed: i64) -> Vec<Batch> {
    STARTS
        .iter()
        .filter(|(listed, _)| *listed == seed)
        .flat_map(|(_, starts)| starts)
        .map(|&(x, z)| Batch {
            min: (x - RADIUS, z - RADIUS),
            max: (x + RADIUS, z + RADIUS),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::plan::SEEDS;
    use super::batches;

    #[test]
    fn every_reference_seed_has_its_structures() {
        for seed in SEEDS {
            assert_eq!(batches(seed).len(), 17, "seed {seed}");
        }
        assert!(batches(1).is_empty());
    }
}
