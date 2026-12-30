//! The test plugin of the events that tell what a player did: it says each back to the
//! player, and logs that a player who quits can still be read, and counts the leave.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use orewyn::prelude::*;

#[orewyn::plugin(id = "test:deeds")]
#[derive(Default)]
struct Deeds;

fn say(ctx: &mut Ctx, player: PlayerHandle, line: String) {
    let _ = ctx.tell(player, &line);
}

#[orewyn::handlers(id = "test:deeds")]
impl Deeds {
    #[orewyn::react("orewyn:player/used")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUsed>) {
        say(ctx, r.event.player, format!("used {}", r.event.item));
    }

    #[orewyn::react("orewyn:player/crafted")]
    fn crafted(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerCrafted>) {
        let e = &r.event;
        say(ctx, e.player, format!("crafted {} {}", e.count, e.item));
    }

    #[orewyn::react("orewyn:player/used-recipe")]
    fn used_recipe(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUsedRecipe>) {
        say(
            ctx,
            r.event.player,
            format!("used recipe {}", r.event.recipe),
        );
    }

    #[orewyn::react("orewyn:player/dropped")]
    fn dropped(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDropped>) {
        let e = &r.event;
        say(ctx, e.player, format!("dropped {} {}", e.count, e.item));
    }

    #[orewyn::react("orewyn:player/picked-up")]
    fn picked_up(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPickedUp>) {
        let e = &r.event;
        say(ctx, e.player, format!("picked up {} {}", e.count, e.item));
    }

    #[orewyn::react("orewyn:player/mined")]
    fn mined(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMined>) {
        say(ctx, r.event.player, format!("mined {}", r.event.block));
    }

    #[orewyn::react("orewyn:player/broke")]
    fn broke(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerBroke>) {
        say(ctx, r.event.player, format!("broke {}", r.event.item));
    }

    #[orewyn::react("orewyn:player/interacted")]
    fn interacted(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerInteracted>) {
        say(ctx, r.event.player, format!("interacted {}", r.event.act));
    }

    #[orewyn::react("orewyn:player/fell")]
    fn fell(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerFell>) {
        say(ctx, r.event.player, format!("fell {:.1}", r.event.blocks));
    }

    #[orewyn::react("orewyn:player/hurt")]
    fn hurt(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerHurt>) {
        say(ctx, r.event.player, format!("hurt {:.1}", r.event.taken));
    }

    #[orewyn::react("orewyn:player/hit")]
    fn hit(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerHit>) {
        let e = &r.event;
        say(ctx, e.player, format!("hit {:.1} {}", e.health, e.swing));
    }

    #[orewyn::react("orewyn:player/died")]
    fn died(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDied>) {
        let by = match &r.event.killer {
            Killer::None => "nothing",
            Killer::Mob(mob) => mob,
            Killer::Player(_) => "a player",
        };
        say(ctx, r.event.player, format!("died by {by}"));
    }

    #[orewyn::react("orewyn:player/quit")]
    fn quit(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerQuit>) {
        let left = ctx.statistic(r.event.player, StatKind::Custom, "minecraft:leave_game");
        ctx.info(format!("quit with leave_game {}", left.unwrap_or(-1)));
        // As a plugin that counts in Orewyn's place does.
        let key = "minecraft:leave_game";
        let _ = ctx.add_statistic(r.event.player, StatKind::Custom, key, 1);
    }
}
