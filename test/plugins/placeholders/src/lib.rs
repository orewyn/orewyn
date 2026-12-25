//! `/show` says, and `/board` shows in the sidebar, a text with the placeholders of
//! `test:economy` and of a plugin that is not there.
#![no_std]

use orewyn::prelude::*;

const LINE: &str = "Coins: {test:economy/balance|0} Rank: {test:missing/rank|none}";

#[orewyn::plugin]
#[derive(Default)]
struct Placeholders;

#[orewyn::handlers]
impl Placeholders {
    #[orewyn::command("show")]
    fn show(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let line = ctx.fill_placeholders(player, LINE);
        ctx.tell(player, &line)?;
        Ok(())
    }

    #[orewyn::command("board")]
    fn board(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let line = ctx.fill_placeholders(player, LINE);
        ctx.sidebar(player, &Text::from("Bank"), &[Text::from(line.as_str())])?;
        Ok(())
    }
}
