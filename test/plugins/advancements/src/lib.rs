//! `test:advancements` adds an advancement that a stick earns, with loot, experience and a
//! function as its reward, and another that nothing reaches.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;

use orewyn::events::{AdvancementLoad, AdvancementReward, LootLoad, PlayerUseOnBlock, Reaction};
use orewyn::prelude::*;

const PRIZE: &str =
    r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:diamond"}]}]}"#;

fn advancement(parent: Option<&str>, icon: &str) -> String {
    let parent = parent.map_or_else(String::new, |p| format!(r#""parent":"{p}","#));
    format!(
        r#"{{{parent}
            "display":{{"icon":{{"id":"{icon}"}},"title":"A stick","description":"Hold a stick"}},
            "criteria":{{"stick":{{"trigger":"minecraft:inventory_changed",
                "conditions":{{"items":[{{"items":"minecraft:stick"}}]}}}}}},
            "rewards":{{"experience":7,"loot":["test:prize"],"function":"test:cheer"}}}}"#
    )
}

#[orewyn::plugin(id = "test:advancements")]
#[derive(Default)]
struct Advancements;

#[orewyn::handlers(id = "test:advancements")]
impl Advancements {
    #[orewyn::react("orewyn:loot/load")]
    fn loot(&mut self, ctx: &mut Ctx, _event: &Reaction<'_, LootLoad>) {
        if let Err(e) = ctx.set_loot_table("test:prize", PRIZE) {
            ctx.warn(e.message());
        }
    }

    #[orewyn::react("orewyn:advancement/load")]
    fn load(&mut self, ctx: &mut Ctx, _event: &Reaction<'_, AdvancementLoad>) {
        // Placing a block is a deed of a client's own action, not of a tick's look.
        let press = r#"{"criteria":{"press":{"trigger":"minecraft:placed_block"}},
            "rewards":{"function":"test:press"}}"#;
        if let Err(e) = ctx.add_advancement("test:press", press) {
            ctx.warn(e.message());
        }
        // The parent of the second is nowhere, so it is left out.
        let added = [
            ("test:stick", advancement(None, "minecraft:stick")),
            (
                "test:orphan",
                advancement(Some("test:missing"), "minecraft:stick"),
            ),
        ];
        for (id, json) in added {
            if let Err(e) = ctx.add_advancement(id, &json) {
                ctx.warn(e.message());
            }
        }
    }

    #[orewyn::react("orewyn:player/use-on-block")]
    fn used(&mut self, _ctx: &mut Ctx, _event: &Reaction<'_, PlayerUseOnBlock>) {}

    #[orewyn::react("orewyn:advancement/reward")]
    fn reward(&mut self, ctx: &mut Ctx, event: &Reaction<'_, AdvancementReward>) {
        let line = format!("reward: {}", event.event.function);
        // A player that left again has a stale handle: nobody is there to tell.
        let _ = ctx.tell(event.event.player, &line);
    }

    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let wrong = [
            ("minecraft:mine", advancement(None, "minecraft:stick")),
            ("test:bad", advancement(None, "minecraft:no_such_item")),
            ("test:air", advancement(None, "minecraft:air")),
            (
                "test:title",
                advancement(None, "minecraft:stick").replace(r#""A stick""#, "{}"),
            ),
        ];
        for (id, json) in wrong {
            if let Err(e) = ctx.add_advancement(id, &json) {
                let _ = ctx.tell(event.player, e.message());
            }
        }
    }
}
