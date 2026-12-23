//! A table of placements and neighbour changes against the states vanilla gives.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::table;

use std::collections::BTreeMap;
use std::path::PathBuf;

use orewyn_vanilla::blocks::VanillaBlocks;
use orewyn_vanilla::worldgen::features::StateRegistry;
use orewyn_world::behaviour::{BlockBehaviour, BlockView, Placed, Placement, Pos, Side};
use table::{AT, CASES};

struct Flat {
    set: BTreeMap<Pos, u32>,
    stone: u32,
    air: u32,
}

impl BlockView for Flat {
    fn state(&self, pos: Pos) -> Option<u32> {
        let ground = if pos[1] < 64 { self.stone } else { self.air };
        Some(self.set.get(&pos).copied().unwrap_or(ground))
    }
}

struct Rules {
    blocks: VanillaBlocks,
    states: StateRegistry,
}

impl Rules {
    fn load() -> Self {
        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
        Self {
            blocks: VanillaBlocks::load(&data).unwrap(),
            states: StateRegistry::load(&data).unwrap(),
        }
    }

    fn state(&self, text: &str) -> u32 {
        self.states
            .parse(&format!("minecraft:{text}"))
            .unwrap_or_else(|| panic!("no state {text}"))
    }

    fn world(&self, set: &[(Pos, &str)]) -> Flat {
        Flat {
            set: set.iter().map(|(p, s)| (*p, self.state(s))).collect(),
            stone: self.state("stone"),
            air: self.state("air"),
        }
    }
}

#[test]
fn placing_gives_the_vanilla_states() {
    let rules = Rules::load();
    let mut wrong = Vec::new();
    for c in CASES {
        let world = rules.world(c.world);
        let item = format!("minecraft:{}", c.item);
        let placement = Placement {
            item: &item,
            against: c.against,
            face: c.face,
            cursor: [0.5, c.height, 0.5],
            yaw: c.yaw,
            pitch: 30.0,
        };
        let got = match rules.blocks.place(&world, &placement) {
            Placed::Blocks(b) => b,
            _ => Vec::new(),
        };
        let want: Vec<(Pos, u32)> = c.placed.iter().map(|(p, s)| (*p, rules.state(s))).collect();
        if got != want {
            let name = |s: &u32| {
                let block = rules.states.name(*s);
                let props = [
                    "facing",
                    "half",
                    "hinge",
                    "shape",
                    "type",
                    "up",
                    "north",
                    "east",
                    "south",
                    "west",
                    "waterlogged",
                    "layers",
                ];
                let set: Vec<String> = props
                    .iter()
                    .filter_map(|p| rules.states.get(*s, p).map(|v| format!("{p}={v}")))
                    .collect();
                format!("{block}[{}]", set.join(","))
            };
            let got: Vec<String> = got
                .iter()
                .map(|(p, s)| format!("{p:?} {}", name(s)))
                .collect();
            wrong.push(format!("{} at {:?}: {got:?}", c.item, c.against));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_neighbour_change_updates_or_breaks_a_block() {
    let rules = Rules::load();
    // state, side that changed, what is there now, result
    let table = [
        ("torch", Side::Down, "air", "air"),
        ("torch", Side::North, "air", "torch"),
        ("wall_torch[facing=south]", Side::North, "air", "air"),
        ("oak_door[half=lower]", Side::Up, "air", "air"),
        (
            "oak_door[half=upper]",
            Side::Down,
            "oak_door[half=lower,open=true]",
            "oak_door[half=upper,open=true]",
        ),
        ("red_bed[facing=south,part=foot]", Side::South, "air", "air"),
        ("oak_fence", Side::East, "stone", "oak_fence[east=true]"),
        ("oak_fence[east=true]", Side::East, "air", "oak_fence"),
        ("grass_block", Side::Up, "snow", "grass_block[snowy=true]"),
        ("poppy", Side::Down, "air", "air"),
    ];
    for (state, side, neighbour, want) in table {
        // The world as it is after the change: nothing around but what changed.
        let mut world = rules.world(&[]);
        world.stone = world.air;
        world.set.insert(side.from(AT), rules.state(neighbour));
        if side != Side::Down {
            world
                .set
                .insert(Side::Down.from(AT), rules.state("grass_block"));
        }
        let got =
            rules
                .blocks
                .update_shape(&world, AT, rules.state(state), side, rules.state(neighbour));
        assert_eq!(
            got,
            rules.state(want),
            "{state} after {neighbour} on {side:?}"
        );
    }
}
