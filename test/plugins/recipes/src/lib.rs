//! `test:recipes` adds one recipe of each kind, removes the vanilla oak planks and replaces
//! the vanilla birch planks in `orewyn:recipe/load`.
#![no_std]
extern crate alloc;

use alloc::format;

use orewyn::events::{Reaction, RecipeLoad};
use orewyn::prelude::*;

fn edit(ctx: &mut Ctx) -> Result<(), Error> {
    ctx.remove_recipe("minecraft:oak_planks")?;
    // Replaces a vanilla recipe by its ID.
    ctx.add_recipe(
        "minecraft:birch_planks",
        r#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:birch_log"],
            "result":{"id":"minecraft:stick","count":7}}"#,
    )?;
    // Dirt makes a named diamond on the grid, cuts into an emerald and smelts into gold.
    ctx.add_recipe(
        "test:craft",
        r#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:dirt"],
            "result":{"id":"minecraft:diamond","count":2,
                      "components":{"minecraft:custom_name":"Prize"}}}"#,
    )?;
    ctx.add_recipe(
        "test:cut",
        r#"{"type":"minecraft:stonecutting","ingredient":"minecraft:dirt",
            "result":{"id":"minecraft:emerald"}}"#,
    )?;
    ctx.add_recipe(
        "test:smelt",
        r#"{"type":"minecraft:smelting","ingredient":"minecraft:dirt","cookingtime":10,
            "result":{"id":"minecraft:gold_ingot"}}"#,
    )?;
    ctx.add_recipe(
        "test:roast",
        r#"{"type":"minecraft:campfire_cooking","ingredient":"minecraft:stick","cookingtime":40,
            "result":{"id":"minecraft:emerald"}}"#,
    )?;
    let smith = |base: &str| {
        format!(
            r#"{{"type":"minecraft:smithing_transform","template":"minecraft:dirt",
                "base":"{base}","addition":"minecraft:stick",
                "result":{{"id":"minecraft:golden_sword"}}}}"#
        )
    };
    ctx.add_recipe("test:smith", &smith("minecraft:wooden_sword"))?;
    // Refused, so nothing comes of it.
    if ctx
        .add_recipe("test:wrong", &smith("minecraft:no_such_item"))
        .is_ok()
    {
        ctx.warn("an unknown item was taken");
    }
    Ok(())
}

#[orewyn::plugin(id = "test:recipes")]
#[derive(Default)]
struct Editor;

#[orewyn::handlers(id = "test:recipes")]
impl Editor {
    #[orewyn::react("orewyn:recipe/load")]
    fn load(&mut self, ctx: &mut Ctx, _event: &Reaction<'_, RecipeLoad>) {
        if let Err(e) = edit(ctx) {
            ctx.warn(e.message());
        }
    }
}
