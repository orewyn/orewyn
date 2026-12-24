//! Saplings and the trees that they grow into.

use orewyn_shared::world::behaviour::Pos;

use super::{AT, Flat, RULES};

#[test]
fn each_sapling_grows_its_tree() {
    for (sapling, log) in [
        ("oak_sapling", "oak_log"),
        ("spruce_sapling", "spruce_log"),
        ("birch_sapling", "birch_log"),
        ("jungle_sapling", "jungle_log"),
        ("acacia_sapling", "acacia_log"),
        ("cherry_sapling", "cherry_log"),
        ("mangrove_propagule", "mangrove_log"),
        ("poplar_sapling", "poplar_log"),
    ] {
        let mut world = Flat::new("grass_block", &[(AT, sapling)]);
        let grown = world.grow(AT, 2000, |w| {
            w.set
                .values()
                .any(|s| RULES.states.name(*s) == format!("minecraft:{log}"))
        });
        assert!(grown, "{sapling}");
    }
}

#[test]
fn dark_oaks_need_four_saplings() {
    let mut one = Flat::new("grass_block", &[(AT, "dark_oak_sapling")]);
    assert!(!one.grow(AT, 500, |w| w.name(AT) != "minecraft:dark_oak_sapling"));
    let four: Vec<(Pos, &str)> = [(0, 0), (1, 0), (0, 1), (1, 1)]
        .map(|(x, z)| ([AT[0] + x, AT[1], AT[2] + z], "dark_oak_sapling"))
        .to_vec();
    let mut world = Flat::new("grass_block", &four);
    assert!(world.grow(AT, 500, |w| w.name(AT) == "minecraft:dark_oak_log"));
}

#[test]
fn a_tree_with_no_room_leaves_the_sapling() {
    let roof = [AT[0], AT[1] + 2, AT[2]];
    let mut world = Flat::new("grass_block", &[(AT, "oak_sapling"), (roof, "bedrock")]);
    assert!(!world.grow(AT, 500, |w| w.name(AT) != "minecraft:oak_sapling"));
    assert_eq!(world.set.len(), 2);
}
