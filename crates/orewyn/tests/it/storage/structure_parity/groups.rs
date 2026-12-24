//! Which structures the block comparison looks at, and how far around their pieces.

use crate::storage::structure_blocks::Group;

/// The groups of the overworld.
pub const OVERWORLD: &[Group] = &[
    Group::boxed(&[
        "minecraft:village_",
        "minecraft:stronghold",
        "minecraft:mineshaft",
    ]),
    // Few mineshaft chunks hold a chest minecart, so they are picked on their own.
    Group {
        carts: true,
        ..Group::boxed(&["minecraft:mineshaft"])
    },
    // The cobblestone foundation of a mansion lies under its pieces.
    Group {
        below: 8,
        ..Group::boxed(&["minecraft:mansion"])
    },
    // The cellar of a desert pyramid lies under its box.
    Group {
        below: 16,
        ..Group::boxed(&[
            "minecraft:desert_pyramid",
            "minecraft:jungle_pyramid",
            "minecraft:swamp_hut",
        ])
    },
    // The netherrack of a ruined portal and its drips reach around the template.
    Group {
        below: 12,
        beside: 14,
        grows: &[
            "minecraft:netherrack",
            "minecraft:magma_block",
            "minecraft:jungle_leaves",
        ],
        ..Group::boxed(&["minecraft:igloo", "minecraft:ruined_portal"])
    },
    Group::boxed(&["minecraft:pillager_outpost"]),
    Group::boxed(&["minecraft:ancient_city"]),
    Group::boxed(&["minecraft:trail_ruins"]),
    Group::boxed(&["minecraft:trial_chambers"]),
    Group::boxed(&["minecraft:abandoned_camp_"]),
    Group::boxed(&["minecraft:monument"]),
    Group::boxed(&["minecraft:ocean_ruin_"]),
    Group::boxed(&["minecraft:shipwreck"]),
    Group::boxed(&["minecraft:buried_treasure"]),
];

/// The groups of the Nether.
pub const NETHER: &[Group] = &[
    Group::boxed(&["minecraft:fortress"]),
    Group::boxed(&["minecraft:bastion_remnant"]),
    Group::boxed(&["minecraft:nether_fossil"]),
    // As in the overworld, netherrack and magma grow around a ruined portal.
    Group {
        below: 12,
        beside: 14,
        grows: &["minecraft:netherrack", "minecraft:magma_block"],
        ..Group::boxed(&["minecraft:ruined_portal"])
    },
];

/// The groups of the End.
pub const END: &[Group] = &[Group::boxed(&["minecraft:end_city"])];
