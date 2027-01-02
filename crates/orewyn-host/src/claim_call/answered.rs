//! `dispense-answered`, `build-answered` and `mob-tool-answered`: what the plugin asked in an
//! earlier call.

use super::{BEHAVIOURS, Done};
use crate::kernel::{Answered, Lent, MobTool, PluginFault};
use crate::plugin::host::cell::Cell;
use crate::plugin::host::host_level::WitWorld;
use crate::plugin::host::item_cost::WitDispense;

type Dispensed<'a> = (WitWorld, u64, u64, u8, &'a str, Option<WitDispense>);
type Built = (WitWorld, u64, u64, u32, bool);
type Used = (WitWorld, u64, u64, bool, Option<u32>);

impl Cell {
    /// Gives the plugin the answer to its question.
    pub(crate) fn answered(
        &mut self,
        level: &Lent,
        seed: u64,
        answered: &Answered,
    ) -> Result<(), PluginFault> {
        self.claim_call(|copy| match answered {
            Answered::Dispense {
                at,
                facing,
                item,
                answer,
            } => {
                let params = |world| -> Dispensed<'_> {
                    let answer = answer.as_ref().and_then(WitDispense::of);
                    (world, seed, *at, *facing, item, answer)
                };
                copy.with_level::<_, Done>(level, BEHAVIOURS, "dispense-answered", params)
                    .map(|(r,)| r)
            }
            Answered::Build { at, head, taken } => {
                let params = |world| -> Built { (world, seed, *at, *head, *taken) };
                copy.with_level::<_, Done>(level, BEHAVIOURS, "build-answered", params)
                    .map(|(r,)| r)
            }
            Answered::MobTool { at, tool, wear } => {
                let params =
                    |world| -> Used { (world, seed, *at, matches!(tool, MobTool::Brush), *wear) };
                copy.with_level::<_, Done>(level, BEHAVIOURS, "mob-tool-answered", params)
                    .map(|(r,)| r)
            }
        })
    }
}
