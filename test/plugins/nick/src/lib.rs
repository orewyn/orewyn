//! `/nick <name>` gives a nickname, `/unnick` takes it away and `/whois <player>` tells
//! the account name and the nickname of a player. `/skin` puts on a uniform skin,
//! `/unskin` takes it off and `/badskin` asks for one without a signature.
//!
//! A nickname that a player types is command text, which moderation plugins check.
#![no_std]

extern crate alloc;

use alloc::format;

use orewyn::npcs::Skin;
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

    #[orewyn::command("skin")]
    fn skin(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        wear(ctx, cmd.player()?, Some(&uniform("c2ln")))
    }

    #[orewyn::command("badskin")]
    fn badskin(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        wear(ctx, cmd.player()?, Some(&uniform("")))
    }

    #[orewyn::command("unskin")]
    fn unskin(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        wear(ctx, cmd.player()?, None)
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

/// A skin whose value is the base64 of `skin`. A real one has Mojang's signature.
fn uniform(signature: &str) -> Skin {
    Skin {
        value: "c2tpbg==".into(),
        signature: signature.into(),
    }
}

fn wear(ctx: &mut Ctx, player: PlayerHandle, skin: Option<&Skin>) -> Result<(), Error> {
    match ctx.set_skin(player, skin) {
        Ok(()) => ctx.tell(player, "Changed.")?,
        Err(e) => ctx.tell(player, e.message())?,
    }
    Ok(())
}
