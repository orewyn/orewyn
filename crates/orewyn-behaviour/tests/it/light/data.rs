//! The light properties that `cargo xtask extract-data` dumps from the vanilla server.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use orewyn_behaviour::light::LightProps;
use orewyn_shared::world::BlockRegistry;

fn vanilla() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let version = std::fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .find(|e| e.path().is_dir())?;
    Some(version.path().join("reports"))
}

#[test]
fn well_known_blocks_have_their_vanilla_light() {
    let Some(dir) = vanilla() else {
        eprintln!("note: no vanilla data; run `cargo xtask extract-data`");
        return;
    };
    let props =
        LightProps::from_report(&std::fs::read_to_string(dir.join("light.json")).unwrap()).unwrap();
    let blocks =
        BlockRegistry::from_report(&std::fs::read_to_string(dir.join("blocks.json")).unwrap())
            .unwrap();
    let state = |name: &str| *props.get(props.class(blocks.state_id(name, &[]).unwrap()));
    let expect: BTreeMap<&str, (u8, u8)> = BTreeMap::from([
        ("minecraft:air", (0, 0)),
        ("minecraft:stone", (0, 15)),
        ("minecraft:glass", (0, 0)),
        ("minecraft:water", (0, 1)),
        ("minecraft:oak_leaves", (0, 1)),
        ("minecraft:torch", (14, 0)),
        ("minecraft:glowstone", (15, 15)),
        ("minecraft:lava", (15, 1)),
        ("minecraft:sea_lantern", (15, 15)),
    ]);
    for (name, (emission, dampening)) in expect {
        let s = state(name);
        assert_eq!((s.emission, s.dampening), (emission, dampening), "{name}");
    }
    assert_eq!(props.class(0), props.air());
    // a bottom slab closes its lower face and leaves the upper one open
    let slab = state("minecraft:smooth_stone_slab");
    assert_eq!(
        slab.faces[0],
        orewyn_behaviour::light::StateLight::full_face()
    );
    assert_eq!(slab.faces[1], [0; 4]);
}
