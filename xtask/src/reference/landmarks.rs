//! The structures that the `structures` set of the overworld records besides the common chunks,
//! which hold almost none: the nearest to the origin of each kind whose blocks Loam builds, for
//! each seed. A new kind adds its positions here.

mod scattered;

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

/// The batches around the structures of `seed`; none for a seed that is not listed.
pub fn batches(seed: i64) -> Vec<Batch> {
    let large = STARTS
        .iter()
        .map(|(listed, starts)| (listed, &starts[..], RADIUS));
    let small = scattered::STARTS
        .iter()
        .map(|(listed, starts)| (listed, &starts[..], scattered::RADIUS));
    large
        .chain(small)
        .filter(|(listed, ..)| **listed == seed)
        .flat_map(|(_, starts, radius)| {
            starts.iter().map(move |&(x, z)| Batch {
                min: (x - radius, z - radius),
                max: (x + radius, z + radius),
            })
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
            assert_eq!(batches(seed).len(), 21, "seed {seed}");
        }
        assert!(batches(1).is_empty());
    }
}
