//! `test:vanilla-recipes` turns on vanilla's crafting and stonecutting recipes in
//! `orewyn:recipe/load`, and asks for a kind that cannot be turned on.
#![no_std]

use orewyn::events::{Reaction, RecipeLoad};
use orewyn::prelude::*;

fn turn_on(ctx: &mut Ctx) -> Result<(), Error> {
    ctx.turn_on_vanilla_recipes("crafting")?;
    ctx.turn_on_vanilla_recipes("stonecutting")?;
    ctx.turn_on_vanilla_recipes("smelting")
}

#[orewyn::plugin(id = "test:vanilla-recipes")]
#[derive(Default)]
struct Recipes;

#[orewyn::handlers(id = "test:vanilla-recipes")]
impl Recipes {
    #[orewyn::react("orewyn:recipe/load")]
    fn load(&mut self, ctx: &mut Ctx, _event: &Reaction<'_, RecipeLoad>) {
        if let Err(e) = turn_on(ctx) {
            ctx.warn(e.message());
        }
    }
}
