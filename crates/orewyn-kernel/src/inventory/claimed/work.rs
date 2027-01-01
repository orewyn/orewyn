//! A claimed smithing table, anvil and grindstone; `patterns` has the loom and the cartography table. A click is worked out without the game, so the plugin
//! is asked first, and the answer holds only for what it was asked about
//! ([ADR-0675](../../../../../docs/adr/ADR-0675-plugins-run-smithing-tables-and-anvils.md),
//! [ADR-0717](../../../../../docs/adr/ADR-0717-plugins-run-grindstones-and-the-core-runs-looms.md)).

use super::super::anvil::Forge;
use super::super::click::{AnyCount, Claimed, Grid, Ground, Slot};
use super::super::container::Kind;
use super::super::layout::Open;
use super::packed;
use crate::kernel::claims::{Answer, Question};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::item::{Forged, ItemStack};
use orewyn_contracts::BlockHook;

/// The stacks of `inputs`, one item of each, packed by slot.
pub(super) fn one_of_each(inputs: &[Option<ItemStack>]) -> Vec<u8> {
    let held: Vec<(u8, ItemStack)> = (0..)
        .zip(inputs)
        .filter_map(|(i, s)| Some((i, s.as_ref()?.with_count(1)?)))
        .collect();
    packed(held.iter().map(|(i, s)| (*i, s)))
}

/// The most points that one take from a claimed grindstone drops, so that no answer spawns
/// orbs without end.
const MOST_GROUND: u32 = 1000;

impl State {
    /// The plugin that runs `hook` of the block that `open` shows. A station that a plugin
    /// opened with no block has the rules of the core.
    pub(in crate::inventory) fn works(&self, open: &Open, hook: BlockHook) -> Option<u16> {
        (!open.free)
            .then(|| self.station(&open.world, open.used, hook))
            .flatten()
    }

    /// The inputs of the station that the player has open; its slot 0 is the output.
    pub(super) fn inputs<const N: usize>(&mut self, player: EntityId) -> [Option<ItemStack>; N] {
        let table = &self.inventory(player).table;
        std::array::from_fn(|i| table.get(i + 1).cloned().flatten())
    }

    /// What the plugins say the claimed station of the open screen makes of its inputs.
    pub(in crate::inventory) fn claimed_answers(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
        grid: Option<&Grid>,
        slots: &[Slot],
    ) -> Claimed {
        Claimed {
            crafted: self.claimed_crafting(player, grid, slots),
            smithed: self.claimed_smithing(player, open),
            ground: self.claimed_grinding(player, open),
            woven: self.claimed_weaving(player, open),
            charting: self.claimed_charting(player, open),
        }
    }

    /// What the plugin of a claimed smithing table says it makes now; `None` on any other
    /// screen.
    fn claimed_smithing(&mut self, player: EntityId, open: Option<&Open>) -> Option<AnyCount> {
        let open = open.filter(|o| o.kind == Kind::Smithing)?;
        let owner = self.works(open, BlockHook::Smith)?;
        let inputs = self.inputs::<3>(player);
        let result = if inputs.iter().all(Option::is_none) {
            None
        } else {
            let items = one_of_each(&inputs);
            match self.ask_station(&open.world, open.used, owner, Question::Smith { items }) {
                Some(Answer::Smithed(Some(made))) => self.read_one(owner, &made),
                _ => None,
            }
        };
        Some(AnyCount { inputs, result })
    }

    /// What the plugin of a claimed grindstone says it makes now; `None` on any other
    /// screen.
    fn claimed_grinding(&mut self, player: EntityId, open: Option<&Open>) -> Option<Ground> {
        let open = open.filter(|o| o.kind == Kind::Grindstone)?;
        let owner = self.works(open, BlockHook::Grind)?;
        let inputs = self.inputs::<2>(player);
        let mut ground = Ground {
            inputs,
            result: None,
            experience: 0,
        };
        if ground.inputs.iter().all(Option::is_none) {
            return Some(ground);
        }
        let held = (0..).zip(&ground.inputs);
        let items = packed(held.filter_map(|(i, s)| Some((i, s.as_ref()?))));
        let question = Question::Grind { items };
        if let Some(Answer::Ground(Some(made))) =
            self.ask_station(&open.world, open.used, owner, question)
        {
            ground.result = self.read_one(owner, &made.becomes);
            ground.experience = made.experience.min(MOST_GROUND);
        }
        Some(ground)
    }

    /// The anvil of the plugin `owner`, asked about the inputs that it holds now.
    pub(in crate::inventory) fn claimed_forge(
        &mut self,
        player: EntityId,
        open: &Open,
        owner: u16,
    ) -> Forge {
        let [input, addition] = self.inputs::<2>(player);
        let forged = input.as_ref().map_or_else(Forged::default, |input| {
            let question = Question::Forge {
                player: self.handles.ensure(player),
                creative: self.game_mode(player) == GameMode::Creative,
                input: packed([(0, input)]),
                addition: packed(addition.iter().map(|s| (0, s))),
                name: self.inventory(player).anvil.name.clone(),
            };
            self.ask_forge(open, owner, question)
        });
        Box::new(move |first, second| {
            if Some(first) == input.as_ref() && second == addition.as_ref() {
                forged.clone()
            } else {
                Forged::default()
            }
        })
    }

    fn ask_forge(&mut self, open: &Open, owner: u16, question: Question) -> Forged {
        let answer = self.ask_station(&open.world, open.used, owner, question);
        let Some(Answer::Forged(Some(made))) = answer else {
            return Forged::default();
        };
        let Some(result) = self.read_one(owner, &made.becomes) else {
            return Forged::default();
        };
        Forged {
            result: Some(result),
            // A client takes nothing that costs no level.
            cost: made.levels.max(1),
            materials: made.used,
            // With no material used, the second input stays.
            only_rename: true,
        }
    }
}
