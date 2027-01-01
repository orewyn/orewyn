//! The test plugins of `orewyn:player/break-block` and `place-block`.

use orewyn::blocks::ItemCost;
use orewyn::prelude::*;

/// Keeps every block as it is.
#[orewyn::plugin(id = "test:build-stop")]
#[derive(Default)]
pub(crate) struct KeepBlocks;

#[orewyn::handlers(id = "test:build-stop")]
impl KeepBlocks {
    #[orewyn::on("orewyn:player/break-block")]
    fn broke(&mut self, _: &mut Ctx, _: &PlayerBreakBlock) -> Decisions<PlayerBreakBlock> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/place-block")]
    fn placed(&mut self, _: &mut Ctx, _: &PlayerPlaceBlock) -> Decisions<PlayerPlaceBlock> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/use-bucket")]
    fn bucket(&mut self, _: &mut Ctx, _: &PlayerUseBucket) -> Decisions<PlayerUseBucket> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/ignite")]
    fn lit(&mut self, _: &mut Ctx, _: &PlayerIgnite) -> Decisions<PlayerIgnite> {
        Decisions::new().cancel()
    }
}

/// Says what it hears about blocks, and lets it all happen.
#[orewyn::plugin(id = "test:build-see")]
#[derive(Default)]
pub(crate) struct SeeBlocks;

#[orewyn::handlers(id = "test:build-see")]
impl SeeBlocks {
    #[orewyn::react("orewyn:player/break-block")]
    fn broke(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerBreakBlock>) {
        let e = &r.event;
        let tool = e.tool.as_deref().unwrap_or("-");
        let drops: String = e
            .drops
            .iter()
            .map(|d| format!(" {}*{}", d.item, d.count))
            .collect();
        let mut text = format!("break {tool} {}{drops}", e.updates.len());
        if e.experience > 0 {
            text = format!("{text} xp {}", e.experience);
        }
        let _ = ctx.tell(e.player, &text);
    }

    #[orewyn::react("orewyn:player/place-block")]
    fn placed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPlaceBlock>) {
        let e = &r.event;
        let text = format!("place {} {}", e.item, e.updates.len());
        let _ = ctx.tell(e.player, &text);
    }

    #[orewyn::react("orewyn:player/use-bucket")]
    fn bucket(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseBucket>) {
        let e = &r.event;
        let text = format!("bucket {} {}", e.item, e.updates.len());
        let _ = ctx.tell(e.player, &text);
    }

    #[orewyn::react("orewyn:player/ignite")]
    fn lit(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerIgnite>) {
        let e = &r.event;
        let text = format!("ignite {} {}", e.item, e.updates.len());
        let _ = ctx.tell(e.player, &text);
    }
}

/// Takes every drop of the block away.
fn without_drops(e: &PlayerBreakBlock) -> Decisions<PlayerBreakBlock> {
    let none = Decisions::new();
    e.drops
        .iter()
        .fold(none, |d, drop| d.remove_drop(drop.clone()))
}

/// Drops nothing at all.
#[orewyn::plugin(id = "test:build-none")]
#[derive(Default)]
pub(crate) struct NoDrops;

#[orewyn::handlers(id = "test:build-none")]
impl NoDrops {
    #[orewyn::on("orewyn:player/break-block")]
    fn broke(&mut self, _: &mut Ctx, e: &PlayerBreakBlock) -> Decisions<PlayerBreakBlock> {
        without_drops(e)
    }
}

/// Swaps what a block drops for two diamonds and seven experience points.
#[orewyn::plugin(id = "test:build-change")]
#[derive(Default)]
pub(crate) struct ChangeDrops;

#[orewyn::handlers(id = "test:build-change")]
impl ChangeDrops {
    #[orewyn::on("orewyn:player/break-block")]
    fn broke(&mut self, _: &mut Ctx, e: &PlayerBreakBlock) -> Decisions<PlayerBreakBlock> {
        without_drops(e)
            .add_drop(BlockDrop::new("minecraft:diamond", 2))
            .set_experience(7)
    }
}

/// Says each item that is used on a block, stops cobblestone and takes the use of a
/// honeycomb and an iron axe.
#[orewyn::plugin(id = "test:item-on-block")]
#[derive(Default)]
pub(crate) struct ItemsOnBlocks;

#[orewyn::handlers(id = "test:item-on-block")]
impl ItemsOnBlocks {
    #[orewyn::on("orewyn:player/use-item-on-block")]
    fn decide(&mut self, _: &mut Ctx, e: &PlayerUseItemOnBlock) -> Decisions<PlayerUseItemOnBlock> {
        match e.item.as_str() {
            "minecraft:cobblestone" => Decisions::new().cancel(),
            "minecraft:honeycomb" => Decisions::new().take(ItemCost::UseOne),
            "minecraft:iron_axe" => Decisions::new().take(ItemCost::Damage(1)),
            _ => Decisions::new(),
        }
    }

    #[orewyn::react("orewyn:player/use-item-on-block")]
    fn heard(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseItemOnBlock>) {
        let e = &r.event;
        let _ = ctx.tell(e.player, &format!("on {} {}", e.item, e.block_id));
    }
}

/// Takes every use that it hears of and uses one item up. Its `items` name the honeycomb.
#[orewyn::plugin(id = "test:take-honeycomb")]
#[derive(Default)]
pub(crate) struct TakeHoneycomb;

#[orewyn::handlers(id = "test:take-honeycomb")]
impl TakeHoneycomb {
    #[orewyn::on("orewyn:player/use-item-on-block")]
    fn decide(&mut self, _: &mut Ctx, _: &PlayerUseItemOnBlock) -> Decisions<PlayerUseItemOnBlock> {
        Decisions::new().take(ItemCost::UseOne)
    }
}

/// Takes every use that it hears of and wears the tool. Its `items` name the iron axe.
#[orewyn::plugin(id = "test:take-axe")]
#[derive(Default)]
pub(crate) struct TakeAxe;

#[orewyn::handlers(id = "test:take-axe")]
impl TakeAxe {
    #[orewyn::on("orewyn:player/use-item-on-block")]
    fn decide(&mut self, _: &mut Ctx, _: &PlayerUseItemOnBlock) -> Decisions<PlayerUseItemOnBlock> {
        Decisions::new().take(ItemCost::Damage(1))
    }
}

/// Takes the iron axe on an oak log alone, as its `blocks` name it.
#[orewyn::plugin(id = "test:strip-log")]
#[derive(Default)]
pub(crate) struct StripLog;

#[orewyn::handlers(id = "test:strip-log")]
impl StripLog {
    #[orewyn::on("orewyn:player/use-item-on-block")]
    fn decide(&mut self, _: &mut Ctx, _: &PlayerUseItemOnBlock) -> Decisions<PlayerUseItemOnBlock> {
        Decisions::new().take(ItemCost::Damage(2))
    }
}

/// Takes the iron axe on a copper block alone, as its `blocks` name it.
#[orewyn::plugin(id = "test:scrape-copper")]
#[derive(Default)]
pub(crate) struct ScrapeCopper;

#[orewyn::handlers(id = "test:scrape-copper")]
impl ScrapeCopper {
    #[orewyn::on("orewyn:player/use-item-on-block")]
    fn decide(&mut self, _: &mut Ctx, _: &PlayerUseItemOnBlock) -> Decisions<PlayerUseItemOnBlock> {
        Decisions::new().take(ItemCost::Damage(3))
    }
}
