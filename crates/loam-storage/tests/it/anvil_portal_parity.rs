//! Igloos and ruined portals against the chunks that vanilla 26.4.1 wrote
//! (`cargo xtask reference-chunks --set structures`).

use super::piece_parity::{Kinds, check};

#[test]
fn igloos_and_ruined_portals_match_the_reference_chunks() {
    check(&Kinds {
        label: "igloos and ruined portals",
        ids: &[
            "igloo",
            "ruined_portal",
            "ruined_portal_desert",
            "ruined_portal_jungle",
            "ruined_portal_swamp",
            "ruined_portal_mountain",
            "ruined_portal_ocean",
        ],
        // The netherrack and its drips reach under and around the template.
        below: 12,
        beside: 14,
        grows: &[
            "minecraft:netherrack",
            "minecraft:magma_block",
            "minecraft:jungle_leaves",
        ],
    });
}
