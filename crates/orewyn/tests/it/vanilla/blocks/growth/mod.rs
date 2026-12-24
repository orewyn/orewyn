//! Growth, decay and bone meal against what vanilla 26.4.1 can give for one tick, and over many
//! ticks.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod bonemeal;
mod bonemeal_plants;
mod columns;
mod crops;
mod spread;
mod trees;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::LazyLock;

use orewyn::vanilla::blocks::VanillaBlocks;
use orewyn::vanilla::worldgen::features::StateRegistry;
use orewyn_shared::world::behaviour::{BlockBehaviour, BlockView, Pos};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

/// Where the block that a test ticks stands: on the ground.
pub const AT: Pos = [8, 64, 8];

pub struct Rules {
    pub blocks: VanillaBlocks,
    pub states: StateRegistry,
}

pub static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    Rules {
        blocks: VanillaBlocks::load(&data).unwrap(),
        states: StateRegistry::load(&data).unwrap(),
    }
});

pub fn state(text: &str) -> u32 {
    RULES
        .states
        .parse(&format!("minecraft:{text}"))
        .unwrap_or_else(|| panic!("no state {text}"))
}

/// A flat world of one ground block below y 64, with one light level everywhere.
pub struct Flat {
    pub set: BTreeMap<Pos, u32>,
    pub ground: u32,
    pub sky: u8,
    pub block: u8,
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
    pub fn new(ground: &str, blocks: &[(Pos, &str)]) -> Self {
        Self {
            set: blocks.iter().map(|(p, s)| (*p, state(s))).collect(),
            ground: state(ground),
            sky: 15,
            block: 0,
        }
    }

    pub fn is(&self, pos: Pos, text: &str) -> bool {
        self.state(pos) == Some(state(text))
    }

    pub fn name(&self, pos: Pos) -> &str {
        RULES.states.name(self.state(pos).unwrap())
    }

    pub fn apply(&mut self, reaction: Reaction) {
        let changes = reaction.changes.into_iter().flat_map(|c| c.blocks);
        self.set.extend(reaction.blocks.into_iter().chain(changes));
    }

    pub fn random_tick(&self, pos: Pos, seed: u64) -> Reaction {
        let at = self.state(pos).unwrap();
        let mut random = TickRandom::new(&[seed]);
        if !RULES.blocks.ticks_randomly(at) {
            return Reaction::default();
        }
        RULES.blocks.random_tick(self, pos, at, &mut random)
    }

    /// Random ticks of one position until `done`, at most `ticks` of them.
    pub fn grow(&mut self, pos: Pos, ticks: u64, done: impl Fn(&Self) -> bool) -> bool {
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
    pub fn outcomes(&self, pos: Pos, to: Pos) -> BTreeSet<u32> {
        (0..4000)
            .flat_map(|seed| {
                let r = self.random_tick(pos, seed);
                let changes = r.changes.into_iter().flat_map(|c| c.blocks);
                // A block that decays leaves air.
                let air = state("air");
                let decays = r.decays.into_iter().map(move |p| (p, air));
                r.blocks
                    .into_iter()
                    .chain(changes)
                    .chain(decays)
                    .collect::<Vec<_>>()
            })
            .filter_map(|(p, s)| (p == to).then_some(s))
            .collect()
    }
}

pub fn only(blocks: &[&str]) -> BTreeSet<u32> {
    blocks.iter().map(|b| state(b)).collect()
}
