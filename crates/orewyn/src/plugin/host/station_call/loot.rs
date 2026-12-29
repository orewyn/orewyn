//! The question `fill-loot` of `orewyn:block/station`.

use wasmtime::component::{ComponentType, Lift, Lower};

use super::{Answered, STATIONS};
use crate::kernel::{Answer, ContainerChoice, Lent, PluginFault, Question};
use crate::plugin::BlockHook;
use crate::plugin::host::cell::Cell;
use crate::plugin::host::host_level::WitWorld;

/// The record `container-loot`, which goes both ways.
#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct WitContainerLoot {
    table: String,
    seed: i64,
    luck: f32,
}

impl Cell {
    /// Asks the plugin what fills a container.
    pub(super) fn fill_loot(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        question: &Question,
    ) -> Result<Answer, PluginFault> {
        let Question::FillLoot {
            vehicle,
            opener,
            asked,
        } = question
        else {
            return Err(PluginFault::Failed("not the question of a loot".to_owned()));
        };
        self.claim_call(|copy| {
            let params = |world: WitWorld| {
                let opener: Option<WitWorld> = (*opener).map(Into::into);
                let asked = WitContainerLoot {
                    table: asked.table.clone(),
                    seed: asked.seed,
                    luck: asked.luck,
                };
                (world, seed, at, vehicle.as_deref(), opener, asked)
            };
            let name = BlockHook::Loot.export();
            copy.with_level::<_, Answered<Option<WitContainerLoot>>>(level, STATIONS, name, params)
                .map(|(r,)| r.map(|l| Answer::Loot(l.map(choice))))
        })
    }
}

fn choice(loot: WitContainerLoot) -> ContainerChoice {
    ContainerChoice {
        table: loot.table,
        seed: loot.seed,
        luck: if loot.luck.is_finite() {
            loot.luck
        } else {
            0.0
        },
    }
}
