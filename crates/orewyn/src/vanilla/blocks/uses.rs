//! What a click on a block and the use of an item do.

use orewyn_shared::world::behaviour::{BlockUse, BlockView, Held, ItemUse, Used};
use orewyn_shared::world::ticks::Reaction;

use super::VanillaBlocks;
use super::families::{self, fluid};
use super::family::family;

impl VanillaBlocks {
    pub(super) fn clicked(&self, view: &dyn BlockView, used: &BlockUse<'_>) -> Used {
        let w = self.world(view);
        let state = w.get(used.pos);
        match family(&w, state).clicked(&w, state, used.yaw) {
            None => families::fire::ignite::use_block(&w, used),
            Some(next) => Used::Done {
                reaction: Reaction {
                    blocks: vec![(used.pos, next)],
                    ..Reaction::default()
                },
                held: Held::Keep,
            },
        }
    }

    pub(super) fn used(&self, view: &dyn BlockView, used: &ItemUse<'_>) -> Used {
        let w = self.world(view);
        if let done @ (Used::Done { .. } | Used::Refused) = families::plants::lily_pad(&w, used) {
            return done;
        }
        match fluid::use_item(&w, used) {
            Used::NotMine => families::fire::ignite::use_item(&w, used),
            done => done,
        }
    }
}
