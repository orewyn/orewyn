//! `/pay <amount>` sets the caller's `test:economy/balance`; `/hang` runs past the call
//! deadline and `/boom` traps.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Economy;

#[orewyn::handlers]
impl Economy {
    #[orewyn::command("pay <amount:word>")]
    fn pay(&mut self, ctx: &mut Ctx, cmd: &Command, amount: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        ctx.set_placeholder(player, "balance", amount)?;
        ctx.tell(player, "paid")?;
        Ok(())
    }

    #[orewyn::command("hang")]
    fn hang(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let mut spins = 0_u64;
        while core::hint::black_box(spins) != u64::MAX {
            spins = spins.wrapping_add(1) % 1000;
        }
        Ok(())
    }

    #[orewyn::command("boom")]
    fn boom(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        panic!("a trap of the provider")
    }
}
