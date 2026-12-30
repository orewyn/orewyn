//! The test plugins of `orewyn:player/drop-item`, `pickup-item`, `consume-item` and
//! `damage-item`, and of an `[items]` claim.

use orewyn::prelude::*;

/// Keeps every item where and as it is.
#[orewyn::plugin(id = "test:items-stop")]
#[derive(Default)]
pub(crate) struct KeepItems;

#[orewyn::handlers(id = "test:items-stop")]
impl KeepItems {
    #[orewyn::on("orewyn:player/drop-item")]
    fn dropped(&mut self, _: &mut Ctx, _: &PlayerDropItem) -> Decisions<PlayerDropItem> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/pickup-item")]
    fn picked(&mut self, _: &mut Ctx, _: &PlayerPickupItem) -> Decisions<PlayerPickupItem> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/consume-item")]
    fn consumed(&mut self, _: &mut Ctx, _: &PlayerConsumeItem) -> Decisions<PlayerConsumeItem> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/damage-item")]
    fn damaged(&mut self, _: &mut Ctx, _: &PlayerDamageItem) -> Decisions<PlayerDamageItem> {
        Decisions::new().cancel()
    }
}

/// Keeps every item unworn, and lets everything else happen.
#[orewyn::plugin(id = "test:items-unworn")]
#[derive(Default)]
pub(crate) struct UnwornItems;

#[orewyn::handlers(id = "test:items-unworn")]
impl UnwornItems {
    #[orewyn::on("orewyn:player/damage-item")]
    fn damaged(&mut self, _: &mut Ctx, _: &PlayerDamageItem) -> Decisions<PlayerDamageItem> {
        Decisions::new().cancel()
    }
}

/// Says what it hears about items, and lets it all happen.
#[orewyn::plugin(id = "test:items-see")]
#[derive(Default)]
pub(crate) struct SeeItems;

#[orewyn::handlers(id = "test:items-see")]
impl SeeItems {
    #[orewyn::react("orewyn:player/drop-item")]
    fn dropped(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDropItem>) {
        let e = &r.event;
        let _ = ctx.tell(e.player, &format!("drop {} {}", e.item, e.count));
    }

    #[orewyn::react("orewyn:player/pickup-item")]
    fn picked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPickupItem>) {
        let e = &r.event;
        let _ = ctx.tell(e.player, &format!("pickup {} {}", e.item, e.count));
    }

    #[orewyn::react("orewyn:player/consume-item")]
    fn consumed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerConsumeItem>) {
        let _ = ctx.tell(r.event.player, &format!("consume {}", r.event.item));
    }

    #[orewyn::react("orewyn:player/damage-item")]
    fn damaged(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDamageItem>) {
        let e = &r.event;
        let text = format!("damage {} {} {}", e.item, e.damage, e.breaks);
        let _ = ctx.tell(e.player, &text);
    }
}

/// Claims golden apples and sticks, and says what it hears of a finished use: all that the
/// player gets of one.
#[orewyn::plugin(id = "test:items-claim")]
#[derive(Default)]
pub(crate) struct ClaimItems;

#[orewyn::handlers(id = "test:items-claim")]
impl ClaimItems {
    #[orewyn::react("orewyn:player/consume-item")]
    fn consumed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerConsumeItem>) {
        let name = r.event.stack.name_text().unwrap_or_default();
        let text = format!("claim {} {name}", r.event.item);
        let _ = ctx.tell(r.event.player, &text);
    }
}
