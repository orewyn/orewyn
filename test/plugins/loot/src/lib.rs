//! `test:loot` changes loot tables in `orewyn:loot/load`. `test:loot-viewer` tells each player
//! who enters what a roll of those tables gives, and what an edit that is wrong says.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::events::{LootLoad, Reaction};
use orewyn::prelude::*;

fn pool(item: &str) -> String {
    format!(r#"{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"{item}"}}]}}"#)
}

fn edit(ctx: &mut Ctx) -> Result<(), Error> {
    // A pool on a vanilla table, a new table, and a replaced vanilla table.
    ctx.add_loot_pool("minecraft:blocks/dirt", "gem", &pool("minecraft:diamond"))?;
    let gift = format!(r#"{{"pools":[{}]}}"#, pool("minecraft:stick"));
    ctx.set_loot_table("test:gift", &gift)?;
    let sand = ctx.vanilla_loot_table("minecraft:blocks/sand")?;
    let sand = sand.replace("minecraft:sand\"", "minecraft:glass\"");
    ctx.set_loot_table("minecraft:blocks/sand", &sand)
}

#[orewyn::plugin(id = "test:loot")]
#[derive(Default)]
struct Editor;

#[orewyn::handlers(id = "test:loot")]
impl Editor {
    #[orewyn::react("orewyn:loot/load")]
    fn load(&mut self, ctx: &mut Ctx, _event: &Reaction<'_, LootLoad>) {
        if let Err(e) = edit(ctx) {
            ctx.warn(e.message());
        }
    }
}

fn told(ctx: &mut Ctx, table: &str) -> String {
    match ctx.roll_loot(table, 1) {
        Ok(stacks) => {
            let stacks: Vec<_> = stacks
                .iter()
                .map(|s| format!("{} x{}", s.item, s.count))
                .collect();
            format!("{table}: {}", stacks.join(", "))
        }
        Err(e) => e.message().to_string(),
    }
}

#[orewyn::plugin(id = "test:loot-viewer")]
#[derive(Default)]
struct Viewer;

#[orewyn::handlers(id = "test:loot-viewer")]
impl Viewer {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let tables = [
            "minecraft:blocks/dirt",
            "test:gift",
            "minecraft:blocks/sand",
        ];
        let mut lines: Vec<_> = tables.iter().map(|t| told(ctx, t)).collect();
        let bad = pool("minecraft:no_such_item");
        if let Err(e) = ctx.add_loot_pool("minecraft:blocks/dirt", "bad", &bad) {
            lines.push(e.message().to_string());
        }
        for line in lines {
            // A player that left again has a stale handle: nobody is there to tell.
            let _ = ctx.tell(event.player, &line);
        }
    }
}

orewyn::export!(Editor, Viewer);
