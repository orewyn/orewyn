//! A claimed smithing table and anvil. A click is worked out without the game, so the plugin
//! is asked first, and the answer holds only for what it was asked about
//! ([ADR-0674](../../../../../../docs/adr/ADR-0674-plugins-run-smithing-tables-and-anvils.md)).

use super::super::anvil::Forge;
use super::super::click::Smithed;
use super::super::container::Kind;
use super::super::layout::Open;
use super::packed;
use crate::kernel::claims::{Answer, Question};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::item::{Forged, ItemStack};
use crate::plugin::BlockHook;

impl State {
    /// The plugin that runs `hook` of the block that `open` shows. A station that a plugin
    /// opened with no block has the rules of the core.
    pub(in crate::kernel::inventory) fn works(&self, open: &Open, hook: BlockHook) -> Option<u16> {
        (!open.free)
            .then(|| self.station(&open.world, open.used, hook))
            .flatten()
    }

    /// The inputs of the station that the player has open; its slot 0 is the output.
    fn inputs<const N: usize>(&mut self, player: EntityId) -> [Option<ItemStack>; N] {
        let table = &self.inventory(player).table;
        std::array::from_fn(|i| table.get(i + 1).cloned().flatten())
    }

    /// What the plugin of a claimed smithing table says it makes now; `None` on any other
    /// screen.
    pub(in crate::kernel::inventory) fn claimed_smithing(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
    ) -> Option<Smithed> {
        let open = open.filter(|o| o.kind == Kind::Smithing)?;
        let owner = self.works(open, BlockHook::Smith)?;
        let inputs = self.inputs::<3>(player);
        let held: Vec<(u8, ItemStack)> = (0..)
            .zip(&inputs)
            .filter_map(|(i, s)| Some((i, s.as_ref()?.with_count(1)?)))
            .collect();
        let result = if held.is_empty() {
            None
        } else {
            let items = packed(held.iter().map(|(i, s)| (*i, s)));
            match self.ask_station(&open.world, open.used, owner, Question::Smith { items }) {
                Some(Answer::Smithed(Some(made))) => self.read_one(owner, &made),
                _ => None,
            }
        };
        Some(Smithed { inputs, result })
    }

    /// The anvil of the plugin `owner`, asked about the inputs that it holds now.
    pub(in crate::kernel::inventory) fn claimed_forge(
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
                name: self.inventory(player).anvil_name.clone(),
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
