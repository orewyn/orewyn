//! Says on which tick after the join each timer of a player runs.
#![no_std]

extern crate alloc;

use alloc::vec::Vec;

use orewyn::prelude::*;

const SINCE: &str = "test:timers/since";

#[orewyn::plugin]
struct Timers;

#[orewyn::handlers]
impl Timers {
    /// A player without the component is new: note the tick and set the timers.
    #[orewyn::tick]
    fn join(&mut self, ctx: &mut Ctx) {
        let fresh: Vec<PlayerHandle> = ctx
            .query("fresh")
            .map_or_else(Vec::new, |q| q.players().collect());
        let now = u32::try_from(ctx.tick()).unwrap_or(0);
        let _ = ctx.write("fresh", SINCE, &alloc::vec![now; fresh.len()]);
        for p in fresh {
            let _ = ctx.after(&format!("once {p:?}"), 30);
            let _ = ctx.every(&format!("beat {p:?}"), 15);
            let _ = ctx.after(&format!("stop {p:?}"), 50);
        }
    }

    /// Fails on purpose: the error must reach the log.
    #[orewyn::react("orewyn:player/join")]
    fn greet(&mut self, _ctx: &mut Ctx, _r: &Reaction<PlayerJoin>) -> Result<(), Error> {
        Err(Error::new("nobody to greet"))
    }

    /// The last timer of a player fails too, after it has done its work.
    #[orewyn::timer]
    fn due(&mut self, ctx: &mut Ctx, name: &str) -> Result<(), Error> {
        let Some((kind, _)) = name.split_once(' ') else {
            return Ok(());
        };
        let Some(query) = ctx.query("players") else {
            return Ok(());
        };
        let found = query
            .players()
            .zip(query.column::<u32>(SINCE).iter())
            .find(|(p, _)| name == format!("{kind} {p:?}"));
        let Some((player, since)) = found else {
            return Ok(());
        };
        let after = ctx.tick().saturating_sub(u64::from(since));
        let text = if kind == "stop" {
            let cancelled = ctx.cancel(&format!("beat {player:?}")).unwrap_or(false);
            format!("stop {after} {cancelled}")
        } else {
            format!("{kind} {after}")
        };
        let _ = ctx.tell(player, &text);
        if kind == "stop" {
            return Err(Error::new("the last timer"));
        }
        Ok(())
    }
}
