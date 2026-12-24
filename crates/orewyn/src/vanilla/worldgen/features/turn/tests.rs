use std::path::Path;

use crate::vanilla::worldgen::features::registry::StateRegistry;
use crate::vanilla::worldgen::structure::{Mirror, Rotation};

fn registry() -> Option<StateRegistry> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return None;
    }
    Some(StateRegistry::load(&dir).expect("registry"))
}

/// Each case is a state, then what a quarter turn clockwise, a `left_right` flip and a
/// `front_back` flip make of it.
#[test]
fn states_turn_and_flip_as_vanilla_does() {
    let Some(registry) = registry() else { return };
    let state = |text: &str| registry.parse(&format!("minecraft:{text}")).expect("state");
    let cases = [
        [
            "furnace[facing=north]",
            "furnace[facing=east]",
            "furnace[facing=south]",
            "furnace[facing=north]",
        ],
        [
            "oak_log[axis=x]",
            "oak_log[axis=z]",
            "oak_log[axis=x]",
            "oak_log[axis=x]",
        ],
        [
            "oak_sign[rotation=3]",
            "oak_sign[rotation=7]",
            "oak_sign[rotation=5]",
            "oak_sign[rotation=13]",
        ],
        [
            "oak_fence[north=true,east=true]",
            "oak_fence[east=true,south=true]",
            "oak_fence[south=true,east=true]",
            "oak_fence[north=true,west=true]",
        ],
        [
            "rail[shape=south_east]",
            "rail[shape=south_west]",
            "rail[shape=north_east]",
            "rail[shape=south_west]",
        ],
        [
            "rail[shape=ascending_north]",
            "rail[shape=ascending_east]",
            "rail[shape=ascending_south]",
            "rail[shape=ascending_north]",
        ],
        [
            "oak_stairs[facing=north,shape=inner_left]",
            "oak_stairs[facing=east,shape=inner_left]",
            "oak_stairs[facing=south,shape=inner_right]",
            "oak_stairs[facing=north,shape=inner_left]",
        ],
        [
            "oak_door[facing=east,hinge=left]",
            "oak_door[facing=south,hinge=left]",
            "oak_door[facing=east,hinge=right]",
            "oak_door[facing=west,hinge=right]",
        ],
        [
            "jigsaw[orientation=up_north]",
            "jigsaw[orientation=up_east]",
            "jigsaw[orientation=up_south]",
            "jigsaw[orientation=up_north]",
        ],
    ];
    for [from, turned, left_right, front_back] in cases {
        let got = [
            registry.rotate(state(from), Rotation::Clockwise90),
            registry.mirror(state(from), Mirror::LeftRight),
            registry.mirror(state(from), Mirror::FrontBack),
        ];
        assert_eq!(got, [turned, left_right, front_back].map(state), "{from}");
    }
}
