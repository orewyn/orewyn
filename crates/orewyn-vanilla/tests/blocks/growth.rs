//! Growth and decay against what vanilla 26.4.1 can give for one tick, and over many ticks.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::LazyLock;

use orewyn_vanilla::blocks::VanillaBlocks;
use orewyn_vanilla::worldgen::features::StateRegistry;
use orewyn_world::behaviour::{BlockBehaviour, BlockView, Pos, Side};
use orewyn_world::ticks::{Reaction, TickRandom};

/// Where the block that a test ticks stands: on the ground.
const AT: Pos = [8, 64, 8];

struct Rules {
    blocks: VanillaBlocks,
    states: StateRegistry,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    Rules {
        blocks: VanillaBlocks::load(&data).unwrap(),
        states: StateRegistry::load(&data).unwrap(),
    }
});

fn state(text: &str) -> u32 {
    RULES
        .states
        .parse(&format!("minecraft:{text}"))
        .unwrap_or_else(|| panic!("no state {text}"))
}

/// A flat world of one ground block below y 64, with one light level everywhere.
struct Flat {
    set: BTreeMap<Pos, u32>,
    ground: u32,
    sky: u8,
    block: u8,
}

impl BlockView for Flat {
    fn state(&self, pos: Pos) -> Option<u32> {
        let under = if pos[1] < AT[1] {
            self.ground
        } else {
            state("air")
        };
        Some(self.set.get(&pos).copied().unwrap_or(under))
    }

    fn light(&self, _: Pos) -> Option<(u8, u8)> {
        Some((self.sky, self.block))
    }
}

impl Flat {
    fn new(ground: &str, blocks: &[(Pos, &str)]) -> Self {
        Self {
            set: blocks.iter().map(|(p, s)| (*p, state(s))).collect(),
            ground: state(ground),
            sky: 15,
            block: 0,
        }
    }

    fn is(&self, pos: Pos, text: &str) -> bool {
        self.state(pos) == Some(state(text))
    }

    fn name(&self, pos: Pos) -> &str {
        RULES.states.name(self.state(pos).unwrap())
    }

    fn apply(&mut self, reaction: Reaction) {
        let changes = reaction.changes.into_iter().flat_map(|c| c.blocks);
        self.set.extend(reaction.blocks.into_iter().chain(changes));
    }

    fn random_tick(&self, pos: Pos, seed: u64) -> Reaction {
        let at = self.state(pos).unwrap();
        let mut random = TickRandom::new(&[seed]);
        if !RULES.blocks.ticks_randomly(at) {
            return Reaction::default();
        }
        RULES.blocks.random_tick(self, pos, at, &mut random)
    }

    /// Random ticks of one position until `done`, at most `ticks` of them.
    fn grow(&mut self, pos: Pos, ticks: u64, done: impl Fn(&Self) -> bool) -> bool {
        for seed in 0..ticks {
            let reaction = self.random_tick(pos, seed);
            self.apply(reaction);
            if done(self) {
                return true;
            }
        }
        false
    }

    /// Every state that one random tick of `pos` can put at `to`.
    fn outcomes(&self, pos: Pos, to: Pos) -> BTreeSet<u32> {
        (0..4000)
            .flat_map(|seed| {
                let r = self.random_tick(pos, seed);
                let changes = r.changes.into_iter().flat_map(|c| c.blocks);
                r.blocks.into_iter().chain(changes).collect::<Vec<_>>()
            })
            .filter_map(|(p, s)| (p == to).then_some(s))
            .collect()
    }
}

fn only(blocks: &[&str]) -> BTreeSet<u32> {
    blocks.iter().map(|b| state(b)).collect()
}

/// One block, what it stands on, and the one thing a random tick can turn it into.
#[test]
fn a_tick_gives_only_the_next_age() {
    for (ground, from, to) in [
        ("farmland", "wheat[age=0]", "wheat[age=1]"),
        ("farmland", "carrots[age=6]", "carrots[age=7]"),
        ("farmland", "beetroots[age=2]", "beetroots[age=3]"),
        ("farmland", "torchflower_crop[age=1]", "torchflower"),
        ("soul_sand", "nether_wart[age=0]", "nether_wart[age=1]"),
        (
            "grass_block",
            "sweet_berry_bush[age=1]",
            "sweet_berry_bush[age=2]",
        ),
        ("sand", "cactus[age=3]", "cactus[age=4]"),
        ("stone", "copper_block", "exposed_copper"),
        ("stone", "exposed_cut_copper", "weathered_cut_copper"),
        (
            "stone",
            "cut_copper_stairs[facing=east,half=top]",
            "exposed_cut_copper_stairs[facing=east,half=top]",
        ),
    ] {
        let world = Flat::new(ground, &[(AT, from)]);
        assert_eq!(world.outcomes(AT, AT), only(&[to]), "{from}");
    }
}

#[test]
fn full_grown_and_waxed_blocks_do_not_tick() {
    for block in [
        "wheat[age=7]",
        "beetroots[age=3]",
        "nether_wart[age=3]",
        "oxidized_copper",
        "waxed_copper_block",
        "oak_leaves[persistent=true]",
        "kelp[age=25]",
    ] {
        assert!(!RULES.blocks.ticks_randomly(state(block)), "{block}");
    }
}

#[test]
fn crops_need_light() {
    let mut dark = Flat::new("farmland", &[(AT, "wheat[age=0]")]);
    dark.sky = 8;
    assert!(dark.outcomes(AT, AT).is_empty());
}

#[test]
fn a_wheat_crop_matures() {
    let mut world = Flat::new("farmland[moisture=7]", &[(AT, "wheat")]);
    assert!(world.grow(AT, 500, |w| w.is(AT, "wheat[age=7]")));
}

#[test]
fn a_stem_grows_up_and_puts_its_fruit_beside_it() {
    let mut world = Flat::new("farmland", &[(AT, "pumpkin_stem[age=7]")]);
    world.ground = state("dirt");
    assert!(world.grow(AT, 500, |w| w.name(AT) == "minecraft:attached_pumpkin_stem"));
    let fruit = world.set.values().filter(|s| **s == state("pumpkin"));
    assert_eq!(fruit.count(), 1);
}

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

#[test]
fn grass_spreads_onto_dirt_and_dies_under_stone() {
    let beside = [AT[0] + 1, AT[1] - 1, AT[2]];
    let ground = [AT[0], AT[1] - 1, AT[2]];
    let mut world = Flat::new("dirt", &[(ground, "grass_block")]);
    assert!(world.grow(ground, 100, |w| w.name(beside) == "minecraft:grass_block"));
    world.apply(Reaction {
        blocks: vec![(AT, state("stone"))],
        ..Reaction::default()
    });
    assert_eq!(world.outcomes(ground, ground), only(&["dirt"]));
}

#[test]
fn leaves_far_from_a_log_decay() {
    let leaves = "oak_leaves[distance=7,persistent=false]";
    let world = Flat::new("stone", &[(AT, leaves)]);
    assert_eq!(world.outcomes(AT, AT), only(&["air"]));
    let log = [AT[0] + 1, AT[1], AT[2]];
    let near = Flat::new("stone", &[(AT, leaves), (log, "oak_log")]);
    let mut random = TickRandom::new(&[0]);
    let tick = RULES
        .blocks
        .scheduled_tick(&near, AT, state(leaves), &mut random);
    let want = state("oak_leaves[distance=1,persistent=false]");
    assert_eq!(tick.blocks, [(AT, want)]);
}

#[test]
fn ice_and_snow_melt_near_light() {
    for (block, into, melts_at) in [("ice", "water", 11), ("snow", "air", 12)] {
        let mut world = Flat::new("stone", &[(AT, block)]);
        world.block = melts_at - 1;
        assert!(world.outcomes(AT, AT).is_empty(), "{block}");
        world.block = melts_at;
        assert_eq!(world.outcomes(AT, AT), only(&[into]), "{block}");
    }
}

/// Grows upward until the plant is `most` blocks tall, and no taller.
fn column(ground: &str, plant: &str, extra: &[(Pos, &str)], most: i32) {
    let mut blocks = vec![(AT, plant)];
    blocks.extend_from_slice(extra);
    let mut world = Flat::new(ground, &blocks);
    for seed in 0..3000 {
        for y in 0..most + 2 {
            let pos = [AT[0], AT[1] + y, AT[2]];
            let reaction = world.random_tick(pos, seed * 31 + u64::from(y.unsigned_abs()));
            world.apply(reaction);
        }
    }
    let height = (0..20)
        .take_while(|y| {
            format!("minecraft:{plant}").starts_with(world.name([AT[0], AT[1] + y, AT[2]]))
        })
        .count();
    assert_eq!(height, most.unsigned_abs() as usize, "{plant}");
}

#[test]
fn cane_and_cactus_stop_at_three_blocks() {
    column("sand", "sugar_cane", &[], 3);
    column("sand", "cactus[age=9]", &[], 3);
}

#[test]
fn bamboo_and_vines_grow_in_a_line() {
    let mut bamboo = Flat::new("grass_block", &[(AT, "bamboo_sapling")]);
    let above = [AT[0], AT[1] + 1, AT[2]];
    assert!(bamboo.grow(AT, 200, |w| w.name(above) == "minecraft:bamboo"));
    let vines = Flat::new("stone", &[(AT, "twisting_vines[age=3]")]);
    assert_eq!(vines.outcomes(AT, above), only(&["twisting_vines[age=4]"]));
}

#[test]
fn farmland_dries_and_wets() {
    let ground = [AT[0], AT[1] - 1, AT[2]];
    let water = [AT[0] + 4, AT[1] - 1, AT[2]];
    let dry = Flat::new("stone", &[(ground, "farmland[moisture=3]")]);
    assert_eq!(
        dry.outcomes(ground, ground),
        only(&["farmland[moisture=2]"])
    );
    let wet = Flat::new("stone", &[(ground, "farmland"), (water, "water")]);
    assert_eq!(
        wet.outcomes(ground, ground),
        only(&["farmland[moisture=7]"])
    );
    let bare = Flat::new("stone", &[(ground, "farmland")]);
    assert_eq!(bare.outcomes(ground, ground), only(&["dirt"]));
}

#[test]
fn amethyst_buds_on_budding_amethyst() {
    let above = [AT[0], AT[1] + 1, AT[2]];
    let world = Flat::new("stone", &[(AT, "budding_amethyst")]);
    assert_eq!(
        world.outcomes(AT, above),
        only(&["small_amethyst_bud[facing=up]"])
    );
}

#[test]
fn a_vine_spreads_along_a_wall() {
    let wall: Vec<(Pos, &str)> = (0..3)
        .map(|y| ([AT[0], AT[1] + y, AT[2] - 1], "stone"))
        .chain([([AT[0], AT[1] + 1, AT[2]], "vine[north=true]")])
        .collect();
    let world = Flat::new("stone", &wall);
    let vine = [AT[0], AT[1] + 1, AT[2]];
    assert!(
        world
            .outcomes(vine, AT)
            .contains(&state("vine[north=true]"))
    );
}

/// As vanilla: a vine that loses its support breaks in its scheduled tick, not at once.
#[test]
fn a_growing_vine_breaks_a_tick_after_its_support() {
    for vine in ["twisting_vines", "twisting_vines_plant"] {
        let ground = [AT[0], AT[1] - 1, AT[2]];
        let world = Flat::new("stone", &[(ground, "air"), (AT, vine)]);
        let at = state(vine);
        let kept = RULES
            .blocks
            .update_shape(&world, AT, at, Side::Down, state("air"));
        assert_eq!(kept, at, "{vine}");
        assert!(RULES.blocks.tick_after_update(&world, AT, at).is_some());
        let mut random = TickRandom::new(&[0]);
        let tick = RULES.blocks.scheduled_tick(&world, AT, at, &mut random);
        assert_eq!(tick.blocks, [(AT, state("air"))], "{vine}");
    }
}

#[test]
fn a_new_head_turns_the_old_one_into_the_plant() {
    for (vine, side) in [("twisting_vines", Side::Up), ("weeping_vines", Side::Down)] {
        let head = state(&format!("{vine}[age=3]"));
        let support = side.opposite().from(AT);
        let world = Flat::new(
            "stone",
            &[(support, "stone"), (AT, vine), (side.from(AT), vine)],
        );
        let next = RULES.blocks.update_shape(&world, AT, head, side, head);
        assert_eq!(next, state(&format!("{vine}_plant")), "{vine}");
    }
}
