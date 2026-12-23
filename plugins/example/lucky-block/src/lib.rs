//! `example:lucky-block`: four sponges stand around the middle of the world.
//! Punch or right-click one and something happens; after a while it is back.
//!
//! The settings are `outcome`, which forces one result (`jackpot`, `wings`,
//! `sky`, `cage` or `dud`), and `refill-seconds`, 10 by default.
#![no_std]

mod outcomes;

use orewyn::prelude::*;

use crate::outcomes::{Blocks, Outcome, Palette};

/// The columns that hold a lucky block.
const SPOTS: [[i32; 2]; 4] = [[3, 0], [-3, 0], [0, 3], [0, -3]];
const TICKS_PER_SECOND: u64 = 20;

/// An opened lucky block that comes back.
struct Refill {
    due: u64,
    at: [i32; 3],
    blocks: Blocks,
}

#[orewyn::plugin(id = "example:lucky-block")]
#[derive(Default)]
struct LuckyBlock {
    /// Where the lucky blocks are; empty until their chunks are loaded.
    placed: Vec<[i32; 3]>,
    /// What players punched or used since the last tick.
    hits: Vec<(PlayerHandle, [i32; 3])>,
    refills: Vec<Refill>,
    /// Ticks this copy has run.
    now: u64,
}

#[orewyn::handlers(id = "example:lucky-block")]
impl LuckyBlock {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let welcomed = ctx
            .set_game_mode(event.player, GameMode::Survival)
            .and_then(|()| ctx.tell(event.player, "Punch a sponge to try your luck."));
        report(ctx, welcomed);
    }

    #[orewyn::on("orewyn:player/dig")]
    fn dig(&mut self, _ctx: &mut Ctx, ev: &PlayerDig) -> Decisions<PlayerDig> {
        if ev.stage == DigStage::Start {
            self.hits.push((ev.player, ev.block));
        }
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/use-on-block")]
    fn use_on(&mut self, _ctx: &mut Ctx, ev: &PlayerUseOnBlock) -> Decisions<PlayerUseOnBlock> {
        if ev.hand == Hand::Main {
            self.hits.push((ev.player, ev.block));
        }
        Decisions::new().cancel()
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        self.now += 1;
        let done = self.step(ctx);
        report(ctx, done);
    }
}

impl LuckyBlock {
    fn step(&mut self, ctx: &mut Ctx) -> Result<(), Error> {
        let Some(world) = ctx.scope().world_handle() else {
            return Ok(());
        };
        let blocks = Palette::load(ctx)?;
        if self.placed.is_empty() {
            self.place(ctx, world, blocks)?;
        }
        for (player, at) in core::mem::take(&mut self.hits) {
            // ponytail: trusts the position the client sends, so a cheat client can open a
            // block from far away. Upgrade path: subscribe to moves and check the reach.
            if self.placed.contains(&at) && !self.refills.iter().any(|r| r.at == at) {
                self.open(ctx, world, blocks, (player, at))?;
            }
        }
        let now = self.now;
        let (due, waiting): (Vec<Refill>, Vec<Refill>) = core::mem::take(&mut self.refills)
            .into_iter()
            .partition(|r| r.due <= now);
        self.refills = waiting;
        for refill in due {
            ctx.set_blocks(world, &refill.blocks, false)?;
        }
        Ok(())
    }

    /// Puts a lucky block on the ground of each spot, once all of their chunks are loaded.
    fn place(&mut self, ctx: &mut Ctx, world: WorldHandle, blocks: Palette) -> Result<(), Error> {
        let mut spots = Vec::new();
        for [x, z] in SPOTS {
            let Some(free) = ctx.height(world, HeightKind::MotionBlocking, [x, z])? else {
                return Ok(());
            };
            // A lucky block from before a restart or a reload is used again.
            let below = [x, free - 1, z];
            let kept = ctx.block(world, below)? == Some(blocks.lucky);
            spots.push(if kept { below } else { [x, free, z] });
        }
        let changes: Blocks = spots.iter().map(|at| (*at, blocks.lucky)).collect();
        ctx.set_blocks(world, &changes, false)?;
        self.placed = spots;
        Ok(())
    }

    fn open(
        &mut self,
        ctx: &mut Ctx,
        world: WorldHandle,
        blocks: Palette,
        (player, at): (PlayerHandle, [i32; 3]),
    ) -> Result<(), Error> {
        let forced = ctx.setting("outcome");
        let roll = ctx.random(spot_id(at)).next_u64();
        let outcome = Outcome::choose(forced.as_deref(), roll);
        let changes = outcome.apply(ctx, blocks, player, at)?;
        ctx.set_blocks(world, &changes.now, false)?;
        let seconds = ctx.setting_as::<u64>("refill-seconds").unwrap_or(10);
        self.refills.push(Refill {
            due: self
                .now
                .saturating_add(seconds.saturating_mul(TICKS_PER_SECOND)),
            at,
            blocks: changes.later,
        });
        Ok(())
    }
}

/// A different random stream for each lucky block.
fn spot_id([x, _, z]: [i32; 3]) -> u64 {
    u64::from(x.cast_unsigned()) << 32 | u64::from(z.cast_unsigned())
}

/// A plugin has nobody to return an error to: it goes to the log.
fn report(ctx: &mut Ctx, result: Result<(), Error>) {
    if let Err(e) = result {
        ctx.warn(format!("lucky block: {e:?}"));
    }
}
