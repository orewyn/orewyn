//! The structures of one or a few chunks: the desert pyramid, the jungle temple, the swamp hut,
//! the igloo and the ruined portals of the overworld (the plain one, desert, jungle, swamp,
//! mountain and ocean), in this order.

use super::Batch;

/// How far around its start chunk a structure is recorded.
const RADIUS: i32 = 2;

/// The start chunks by seed, as `WorldStructures::nearest` finds them.
const STARTS: [(i64, [(i32, i32); 10]); 3] = [
    (
        12_345,
        [
            (-320, -304),
            (-95, 2),
            (-126, -106),
            (36, 41),
            (1, 0),
            (-150, 51),
            (-74, 17),
            (-316, 249),
            (83, 89),
            (61, 49),
        ],
    ),
    (
        -7_788_990_011,
        [
            (165, 102),
            (43, 78),
            (224, 239),
            (45, 182),
            (-39, -33),
            (164, 93),
            (55, 104),
            (96, 292),
            (18, 16),
            (-74, 96),
        ],
    ),
    (
        424_242_424_242,
        [
            (385, -300),
            (47, 42),
            (-144, 119),
            (86, -122),
            (18, 9),
            (-180, 222),
            (54, 60),
            (174, 326),
            (-100, 136),
            (2, -34),
        ],
    ),
];

/// The batches around these structures of `seed`.
pub(super) fn batches(seed: i64) -> Vec<Batch> {
    super::around(&STARTS, seed, RADIUS)
}
