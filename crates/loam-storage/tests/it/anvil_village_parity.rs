//! The blocks of villages against the reference chunks ([`crate::piece_parity`]).

use crate::piece_parity::{Kinds, check};

#[test]
fn villages_match_the_reference_chunks() {
    check(&Kinds {
        label: "villages",
        ids: &[
            "village_plains",
            "village_desert",
            "village_savanna",
            "village_snowy",
            "village_taiga",
        ],
        below: 0,
        beside: 0,
        grows: &[],
    });
}
