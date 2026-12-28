//! A claimed loom and cartography table. The client fixes what their slots take and which
//! patterns there are; the plugin says what comes of them.

use super::super::click::{AnyCount, Charting};
use super::super::container::Kind;
use super::super::layout::Open;
use super::work::one_of_each;
use crate::kernel::claims::{Answer, Question};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;

impl State {
    /// What the plugin of a claimed loom says it weaves with the marked pattern; `None` on
    /// any other screen.
    pub(super) fn claimed_weaving(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
    ) -> Option<AnyCount> {
        let open = open.filter(|o| o.kind == Kind::Loom)?;
        let owner = self.works(open, BlockHook::Weave)?;
        let inputs = self.inputs::<3>(player);
        let marked = usize::try_from(self.marked_pattern(player, open)).ok();
        let pattern = marked.and_then(|at| {
            let loom = self.inventories.data.recipes.weaving.as_ref()?;
            let pattern = loom.patterns(inputs[2].as_ref()).get(at)?;
            Some(pattern.to_string())
        });
        let result = pattern.and_then(|pattern| {
            let items = one_of_each(&inputs);
            let question = Question::Weave { items, pattern };
            match self.ask_station(&open.world, open.used, owner, question) {
                Some(Answer::Woven(Some(made))) => self.read_one(owner, &made),
                _ => None,
            }
        });
        Some(AnyCount { inputs, result })
    }

    /// What the plugin of a claimed cartography table says it does; `None` on any other
    /// screen.
    pub(super) fn claimed_charting(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
    ) -> Option<Charting> {
        let open = open.filter(|o| o.kind == Kind::Cartography)?;
        let owner = self.works(open, BlockHook::Chart)?;
        let inputs = self.inputs::<2>(player);
        let mut answer = None;
        if inputs.iter().all(Option::is_some) {
            let items = one_of_each(&inputs);
            let question = Question::Chart { items };
            if let Some(Answer::Charted(given)) =
                self.ask_station(&open.world, open.used, owner, question)
            {
                answer = given;
            }
        }
        Some(Charting { inputs, answer })
    }
}
