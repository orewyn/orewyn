//! The real rules on a flat world of stone below y 64.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use orewyn::vanilla::blocks::VanillaBlocks;
use orewyn::vanilla::worldgen::features::StateRegistry;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::game_rules::GameRules;

pub struct Flat {
    pub set: BTreeMap<Pos, u32>,
    pub stone: u32,
    pub air: u32,
    pub rules: GameRules,
}

impl BlockView for Flat {
    fn state(&self, pos: Pos) -> Option<u32> {
        let ground = if pos[1] < 64 { self.stone } else { self.air };
        Some(self.set.get(&pos).copied().unwrap_or(ground))
    }

    fn game_rules(&self) -> GameRules {
        self.rules
    }
}

pub struct Rules {
    pub blocks: VanillaBlocks,
    pub states: StateRegistry,
}

impl Rules {
    pub fn load() -> Self {
        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
        Self {
            blocks: VanillaBlocks::load(&data).unwrap(),
            states: StateRegistry::load(&data).unwrap(),
        }
    }

    pub fn state(&self, text: &str) -> u32 {
        self.states
            .parse(&format!("minecraft:{text}"))
            .unwrap_or_else(|| panic!("no state {text}"))
    }

    pub fn world(&self, set: &[(Pos, &str)]) -> Flat {
        Flat {
            set: set.iter().map(|(p, s)| (*p, self.state(s))).collect(),
            stone: self.state("stone"),
            air: self.state("air"),
            rules: GameRules::default(),
        }
    }
}
