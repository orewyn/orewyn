//! The test plugin of the interaction and payload events (milestone 0.0.12).

use orewyn::prelude::*;

/// Says what the client did, with the order of the events. Cancels digs and
/// uses of blocks past x = 50, items used looking up, and changes of blocks west of x = 0.
#[orewyn::plugin(id = "test:hands")]
#[derive(Default)]
pub(crate) struct Hands {
    last: u64,
    /// The tick and the arrival in microseconds of each swing.
    swings: Vec<(u64, u128)>,
}

impl Hands {
    fn say(&mut self, ctx: &mut Ctx, player: PlayerHandle, seq: u64, what: &str) {
        let order = if seq > self.last { "" } else { " out of order" };
        self.last = seq;
        let _ = ctx.tell(player, &format!("{what}{order}"));
    }
}

/// Cancels a change of a block west of x = 0.
fn west<E: Cancellable>(BlockPos { x, .. }: BlockPos) -> Decisions<E> {
    if x < 0 {
        Decisions::new().cancel()
    } else {
        Decisions::new()
    }
}

#[orewyn::handlers(id = "test:hands")]
impl Hands {
    #[orewyn::on("orewyn:player/use-item")]
    fn using(&mut self, _: &mut Ctx, ev: &PlayerUseItem) -> Decisions<PlayerUseItem> {
        match ev.rotation {
            Rotation { pitch, .. } if pitch < -80.0 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    #[orewyn::on("orewyn:block/flow")]
    fn flow(&mut self, _: &mut Ctx, ev: &BlockFlow) -> Decisions<BlockFlow> {
        west(ev.to)
    }

    #[orewyn::on("orewyn:block/spread")]
    fn spread(&mut self, _: &mut Ctx, ev: &BlockSpread) -> Decisions<BlockSpread> {
        west(ev.to)
    }

    #[orewyn::on("orewyn:block/explode")]
    fn explode(&mut self, _: &mut Ctx, ev: &BlockExplode) -> Decisions<BlockExplode> {
        west(ev.to)
    }

    #[orewyn::on("orewyn:block/burn")]
    fn burn(&mut self, _: &mut Ctx, ev: &BlockBurn) -> Decisions<BlockBurn> {
        west(ev.to)
    }

    #[orewyn::on("orewyn:block/ignite")]
    fn ignite(&mut self, _: &mut Ctx, ev: &BlockIgnite) -> Decisions<BlockIgnite> {
        west(ev.to)
    }

    #[orewyn::on("orewyn:block/fade")]
    fn fade(&mut self, _: &mut Ctx, ev: &BlockFade) -> Decisions<BlockFade> {
        west(ev.to)
    }

    #[orewyn::on("orewyn:block/form")]
    fn form(&mut self, _: &mut Ctx, ev: &BlockForm) -> Decisions<BlockForm> {
        west(ev.to)
    }

    #[orewyn::on("orewyn:block/decay")]
    fn decay(&mut self, _: &mut Ctx, ev: &BlockDecay) -> Decisions<BlockDecay> {
        west(ev.to)
    }

    #[orewyn::on("orewyn:block/piston")]
    fn piston(&mut self, _: &mut Ctx, ev: &BlockPiston) -> Decisions<BlockPiston> {
        west(ev.to)
    }

    #[orewyn::on("orewyn:player/dig")]
    fn dig(&mut self, _: &mut Ctx, ev: &PlayerDig) -> Decisions<PlayerDig> {
        match ev.block {
            BlockPos { x, .. } if x > 50 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    #[orewyn::on("orewyn:player/use-on-block")]
    fn place(&mut self, _: &mut Ctx, ev: &PlayerUseOnBlock) -> Decisions<PlayerUseOnBlock> {
        match ev.block {
            BlockPos { x, .. } if x > 50 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    // Clicks in a container west of x = 0 are cancelled.
    #[orewyn::on("orewyn:player/container-click")]
    fn container(
        &mut self,
        _: &mut Ctx,
        ev: &PlayerContainerClick,
    ) -> Decisions<PlayerContainerClick> {
        match ev.block {
            Some(BlockPos { x, .. }) if x < 0 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    // Containers west of x = -10 stay shut.
    #[orewyn::on("orewyn:player/container-open")]
    fn open(&mut self, _: &mut Ctx, ev: &PlayerContainerOpen) -> Decisions<PlayerContainerOpen> {
        match ev.block {
            BlockPos { x, .. } if x < -10 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    // No player makes buttons.
    #[orewyn::on("orewyn:player/container-craft")]
    fn craft(&mut self, _: &mut Ctx, ev: &PlayerContainerCraft) -> Decisions<PlayerContainerCraft> {
        if ev.item.ends_with("_button") {
            Decisions::new().cancel()
        } else {
            Decisions::new()
        }
    }

    // A drag over exactly three slots moves nothing.
    #[orewyn::on("orewyn:player/container-drag")]
    fn drag(&mut self, _: &mut Ctx, ev: &PlayerContainerDrag) -> Decisions<PlayerContainerDrag> {
        if ev.slots.len() == 3 {
            Decisions::new().cancel()
        } else {
            Decisions::new()
        }
    }

    #[orewyn::react("orewyn:player/container-close")]
    fn closed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerContainerClose>) {
        let text = format!("closed {:?}", <[i32; 3]>::from(r.event.block));
        self.say(ctx, r.event.player, r.event.seq, &text);
    }

    #[orewyn::react("orewyn:player/container-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerContainerClick>) {
        let e = &r.event;
        let block = e.block.map(<[i32; 3]>::from);
        let text = format!("click {} {:?} {block:?}", e.slot, e.mode);
        self.say(ctx, e.player, e.seq, &text);
    }

    #[orewyn::react("orewyn:player/dig")]
    fn dug(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDig>) {
        let e = &r.event;
        let BlockPos { x, y, z } = e.block;
        let text = format!("dig {:?} {x} {y} {z} {:?}", e.stage, e.face);
        self.say(ctx, e.player, e.seq, &text);
    }

    #[orewyn::react("orewyn:player/use-on-block")]
    fn placed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseOnBlock>) {
        let e = &r.event;
        let (BlockPos { x, y, z }, cursor) = (e.block, e.cursor);
        let Vec3 {
            x: cx,
            y: cy,
            z: cz,
        } = cursor;
        let text = format!(
            "use on {x} {y} {z} {:?} {:?} at {cx} {cy} {cz}",
            e.face, e.hand
        );
        self.say(ctx, e.player, e.seq, &text);
    }

    #[orewyn::react("orewyn:player/swing")]
    fn swung(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSwing>) {
        let after = ctx.arrival().map_or(u128::MAX, |after| after.as_micros());
        self.swings.push((ctx.tick(), after));
        self.say(ctx, r.event.player, r.event.seq, "swing");
    }

    #[orewyn::react("orewyn:player/use-item")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseItem>) {
        let e = &r.event;
        let Rotation { yaw, pitch } = e.rotation;
        let text = format!("use {:?} looking {yaw} {pitch}", e.hand);
        self.say(ctx, e.player, e.seq, &text);
    }

    #[orewyn::react("orewyn:player/held-slot")]
    fn held(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerHeldSlot>) {
        let text = format!("slot {}", r.event.slot);
        self.say(ctx, r.event.player, r.event.seq, &text);
    }

    #[orewyn::react("orewyn:player/payload")]
    fn payload(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPayload>) {
        let e = &r.event;
        // The test asks for what the swings said of their arrival.
        let data = if e.channel == "test:arrivals" {
            let swings = core::mem::take(&mut self.swings).into_iter();
            swings
                .map(|(tick, after)| format!("{tick}:{after} "))
                .collect()
        } else {
            String::from_utf8_lossy(&e.data).into_owned()
        };
        let text = format!("{} {data}", e.channel);
        self.say(ctx, e.player, e.seq, &text);
    }
}
