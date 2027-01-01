//! `/nick <name>` gives a nickname, `/unnick` takes it away and `/whois <player>` tells
//! the account name and the nickname of a player.
//!
//! A nickname that a player types is command text, which moderation plugins check.
#![no_std]

extern crate alloc;

use alloc::format;

use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Nick;

#[orewyn::handlers]
impl Nick {
    #[orewyn::command("nick <name:word>")]
    fn nick(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        match ctx.set_nickname(player, Some(name)) {
            Ok(()) => ctx.tell(player, &format!("You are now {name}."))?,
            Err(e) => ctx.tell(player, e.message())?,
        }
        Ok(())
    }

    #[orewyn::command("unnick")]
    fn unnick(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        ctx.set_nickname(player, None)?;
        Ok(())
    }

    #[orewyn::command("whois <target:player>")]
    fn whois(&mut self, ctx: &mut Ctx, cmd: &Command, target: PlayerHandle) -> Result<(), Error> {
        let account = ctx.player_name(target)?;
        let nickname = ctx.nickname(target)?;
        let nickname = nickname.as_deref().unwrap_or("none");
        ctx.tell(cmd.player()?, &format!("{account}: {nickname}"))?;
        Ok(())
    }
}
