//! The blocks of villages, strongholds and mineshafts against the reference chunks
//! ([`crate::piece_parity`]).

use crate::piece_parity::{Kinds, check};

#[test]
fn structure_pieces_match_the_reference_chunks() {
    check(&Kinds {
        label: "villages, strongholds and mineshafts",
        ids: &[
            "village_plains",
            "village_desert",
            "village_savanna",
            "village_snowy",
            "village_taiga",
            "stronghold",
            "mineshaft",
            "mineshaft_mesa",
        ],
        below: 0,
        beside: 0,
        grows: &[],
    });
}
