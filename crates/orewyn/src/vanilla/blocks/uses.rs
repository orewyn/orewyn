//! What a click on a block and the use of an item do.

use orewyn_shared::world::behaviour::{BlockUse, BlockView, Held, ItemUse, Used};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::VanillaBlocks;
use super::families::{self, fluid};
use super::family::family;

impl VanillaBlocks {
    pub(super) fn clicked(
        &self,
        view: &dyn BlockView,
        used: &BlockUse<'_>,
        random: &mut TickRandom,
    ) -> Used {
        let w = self.world(view);
        if let eye @ Used::Done { .. } = families::portal::use_eye(&w, used) {
            return eye;
        }
        if let done @ Used::Done { .. } = families::cauldron::use_block(&w, used) {
            return done;
        }
        if let done @ Used::Done { .. } = families::composter::use_block(&w, used, random) {
            return done;
        }
        if let done @ Used::Done { .. } = families::pots::use_block(&w, used) {
            return done;
        }
        if let done @ Used::Done { .. } = families::cake::use_block(&w, used) {
            return done;
        }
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

    pub(super) fn used(
        &self,
        view: &dyn BlockView,
        used: &ItemUse<'_>,
        random: &mut TickRandom,
    ) -> Used {
        if used.item == "minecraft:bone_meal" {
            return self.bone_meal(view, used, random);
        }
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
