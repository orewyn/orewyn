//! A plugin asks, from a call on its claimed blocks, what a dispenser does to what another
//! plugin claims, or to the mob in front. Neither another plugin nor the mobs can be reached
//! while this one runs, so the answer comes in a further call of the same tick
//! ([ADR-4071](../../../../docs/adr/ADR-4071-a-plugin-asks-what-a-claim-does-to-its-dispenser.md)).

use orewyn_shared::world::behaviour::{BlockView, DispenseAnswer, Pos};
use orewyn_shared::world::packed;

use super::level::Level;
use crate::kernel::slot::port::Ask;
use crate::kernel::tick::State;
use orewyn_contracts::contracts::Handle;

/// The most questions that one call asks.
const MOST: usize = 256;

/// The most questions that follow one another from their answers.
const DEEPEST: u8 = 8;

/// A tool that a dispenser uses on a mob.
#[derive(Clone, Copy, Debug)]
pub enum MobTool {
    /// Shears.
    Shears,
    /// A brush.
    Brush,
}

/// What a call asked, for after it.
pub(crate) enum Wanted {
    Dispense { at: u64, facing: u8, item: String },
    Build { at: u64, head: u32 },
    MobTool { at: u64, tool: MobTool },
}

/// The answer to a question of a plugin.
pub enum Answered {
    /// What the claim `dispense` of the block at `at` did with `item`.
    Dispense {
        /// Where the block is.
        at: u64,
        /// The way the dispenser faces.
        facing: u8,
        /// The item that the dispenser gives out.
        item: String,
        /// `None` where no plugin claims the block, or the one that does let the item be.
        answer: Option<DispenseAnswer>,
    },
    /// Whether the head at `at` built something, as out of a dispenser.
    Build {
        /// Where the head goes.
        at: u64,
        /// Its state.
        head: u32,
        /// Whether the claim `build`, or else the core, built of it.
        taken: bool,
    },
    /// What `tool` took from the mob in the block at `at`.
    MobTool {
        /// Where the mob is.
        at: u64,
        /// The tool.
        tool: MobTool,
        /// The durability that the tool loses; `None` where it took nothing.
        wear: Option<u32>,
    },
}

impl Level {
    /// Asks what the claim `dispense` of the block at `at` does with `item` of a dispenser that
    /// faces `facing`.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a side or an item that does not exist, a question of a
    /// station, or too many questions.
    pub fn ask_dispense(
        &mut self,
        world: Handle,
        at: u64,
        facing: u8,
        item: String,
    ) -> Result<(), String> {
        self.state_at(at)?;
        if facing > 5 {
            return Err("a side is 0 to 5".to_owned());
        }
        let items = self.chunks.live.items.as_ref();
        if items.is_none_or(|i| i.table.get(&item).is_none()) {
            return Err("no such item".to_owned());
        }
        self.want(world, Wanted::Dispense { at, facing, item })
    }

    /// Asks to build of `head` at `at`, as a dispenser does.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a state that does not exist, a block that is not loaded,
    /// a question of a station, or too many questions.
    pub fn ask_build(&mut self, world: Handle, at: u64, head: u32) -> Result<(), String> {
        self.state_at(at)?;
        let registry = self.chunks.registry();
        if registry.and_then(|r| r.block_name(head)).is_none() {
            return Err("no such block state".to_owned());
        }
        self.want(world, Wanted::Build { at, head })
    }

    /// Asks to use `tool` on the mob in the block at `at`, as a dispenser does.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a block that is not loaded, a question of a station, or
    /// too many questions.
    pub fn ask_mob_tool(&mut self, world: Handle, at: u64, tool: MobTool) -> Result<(), String> {
        self.state_at(at)?;
        self.want(world, Wanted::MobTool { at, tool })
    }

    fn want(&mut self, world: Handle, wanted: Wanted) -> Result<(), String> {
        self.check(world)?;
        if !self.stock.writes {
            return Err("a question of a station asks nothing".to_owned());
        }
        if self.asking >= DEEPEST {
            return Err("too many questions follow one another".to_owned());
        }
        if self.wanted.len() >= MOST {
            return Err("too many questions in one call".to_owned());
        }
        self.wanted.push(wanted);
        Ok(())
    }
}

impl State {
    /// Answers what the plugin of the number `owner` asked in a call on `world`.
    pub(super) fn answer_wanted(&mut self, world: &str, owner: u16, wanted: Vec<Wanted>) {
        for wanted in wanted {
            self.claims.asking += 1;
            let answered = match wanted {
                Wanted::Dispense { at, facing, item } => {
                    let pos = packed::block_at(at).into();
                    let answer = self.dispense_claimed(world, pos, facing, &item);
                    Answered::Dispense {
                        at,
                        facing,
                        item,
                        answer,
                    }
                }
                Wanted::Build { at, head } => {
                    let taken = self.build_asked(world, packed::block_at(at).into(), head);
                    Answered::Build { at, head, taken }
                }
                Wanted::MobTool { at, tool } => {
                    let pos = packed::block_at(at).into();
                    let wear = match tool {
                        MobTool::Shears => self.shear_mobs(world, pos).then_some(1),
                        MobTool::Brush => self.brush_mobs(world, pos),
                    };
                    Answered::MobTool { at, tool, wear }
                }
            };
            self.lend(world, owner, Ask::Answered(answered));
            self.claims.asking -= 1;
        }
    }

    /// What a dispenser that sets `head` in the air at `pos` builds.
    fn build_asked(&mut self, world: &str, pos: Pos, head: u32) -> bool {
        let chunks = self.chunks.get(world);
        let air = chunks.is_some_and(|c| BlockView::state(c, pos) == Some(c.air()));
        air && self.build_with_head(world, pos, head, None)
    }
}
