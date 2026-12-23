//! The test plugin of the interaction and payload events (milestone 0.0.12).

use loam::prelude::*;

/// Says what the client did, with the order of the events. Cancels digs and
/// uses of blocks past x = 50, items used looking up, and flows to x < 0.
#[loam::plugin(id = "test:hands")]
#[derive(Default)]
pub(crate) struct Hands {
    last: u64,
}

impl Hands {
    fn say(&mut self, ctx: &mut Ctx, player: PlayerHandle, seq: u64, what: &str) {
        let order = if seq > self.last { "" } else { " out of order" };
        self.last = seq;
        let _ = ctx.tell(player, &format!("{what}{order}"));
    }
}

#[loam::handlers(id = "test:hands")]
impl Hands {
    #[loam::on("loam:player/use-item")]
    fn using(&mut self, _: &mut Ctx, ev: &PlayerUseItem) -> Decisions<PlayerUseItem> {
        match ev.rotation {
            [_, pitch] if pitch < -80.0 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    #[loam::on("loam:block/flow")]
    fn flow(&mut self, _: &mut Ctx, ev: &BlockFlow) -> Decisions<BlockFlow> {
        match ev.to {
            [x, ..] if x < 0 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    #[loam::on("loam:player/dig")]
    fn dig(&mut self, _: &mut Ctx, ev: &PlayerDig) -> Decisions<PlayerDig> {
        match ev.block {
            [x, ..] if x > 50 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    #[loam::on("loam:player/use-on-block")]
    fn place(&mut self, _: &mut Ctx, ev: &PlayerUseOnBlock) -> Decisions<PlayerUseOnBlock> {
        match ev.block {
            [x, ..] if x > 50 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    // Clicks in a container west of x = 0 are cancelled.
    #[loam::on("loam:player/container-click")]
    fn container(
        &mut self,
        _: &mut Ctx,
        ev: &PlayerContainerClick,
    ) -> Decisions<PlayerContainerClick> {
        match ev.block {
            Some([x, ..]) if x < 0 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    #[loam::react("loam:player/container-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerContainerClick>) {
        let e = &r.event;
        let text = format!("click {} {:?} {:?}", e.slot, e.mode, e.block);
        self.say(ctx, e.player, e.seq, &text);
    }

    #[loam::react("loam:player/dig")]
    fn dug(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDig>) {
        let e = &r.event;
        let [x, y, z] = e.block;
        let text = format!("dig {:?} {x} {y} {z} {:?}", e.stage, e.face);
        self.say(ctx, e.player, e.seq, &text);
    }

    #[loam::react("loam:player/use-on-block")]
    fn placed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseOnBlock>) {
        let e = &r.event;
        let ([x, y, z], [cx, cy, cz]) = (e.block, e.cursor);
        let text = format!(
            "use on {x} {y} {z} {:?} {:?} at {cx} {cy} {cz}",
            e.face, e.hand
        );
        self.say(ctx, e.player, e.seq, &text);
    }

    #[loam::react("loam:player/swing")]
    fn swung(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSwing>) {
        self.say(ctx, r.event.player, r.event.seq, "swing");
    }

    #[loam::react("loam:player/use-item")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseItem>) {
        let e = &r.event;
        let [yaw, pitch] = e.rotation;
        let text = format!("use {:?} looking {yaw} {pitch}", e.hand);
        self.say(ctx, e.player, e.seq, &text);
    }

    #[loam::react("loam:player/held-slot")]
    fn held(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerHeldSlot>) {
        let text = format!("slot {}", r.event.slot);
        self.say(ctx, r.event.player, r.event.seq, &text);
    }

    #[loam::react("loam:player/payload")]
    fn payload(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPayload>) {
        let e = &r.event;
        let text = format!("{} {}", e.channel, String::from_utf8_lossy(&e.data));
        self.say(ctx, e.player, e.seq, &text);
    }
}
