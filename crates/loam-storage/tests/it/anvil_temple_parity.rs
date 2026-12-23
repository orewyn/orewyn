//! The blocks of the desert pyramid, the jungle temple and the swamp hut against the
//! reference chunks ([`crate::piece_parity`]).

use crate::piece_parity::{Kinds, check};

#[test]
fn temples_and_huts_match_the_reference_chunks() {
    check(&Kinds {
        label: "temples and huts",
        ids: &["desert_pyramid", "jungle_pyramid", "swamp_hut"],
        // The cellar of a pyramid lies under its box.
        below: 16,
        beside: 0,
        grows: &[],
    });
}
