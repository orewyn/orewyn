//! `test:cooking-recipes` turns on vanilla's smelting, blasting and smoking recipes in
//! `orewyn:recipe/load`.
#![no_std]

use orewyn::events::{Reaction, RecipeLoad};
use orewyn::prelude::*;

#[orewyn::plugin(id = "test:cooking-recipes")]
#[derive(Default)]
struct Cooking;

#[orewyn::handlers(id = "test:cooking-recipes")]
impl Cooking {
    #[orewyn::react("orewyn:recipe/load")]
    fn load(&mut self, ctx: &mut Ctx, _event: &Reaction<'_, RecipeLoad>) {
        for kind in ["smelting", "blasting", "smoking"] {
            if let Err(e) = ctx.turn_on_vanilla_recipes(kind) {
                ctx.warn(e.message());
            }
        }
    }
}
