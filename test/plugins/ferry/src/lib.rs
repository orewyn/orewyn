//! The test plugin of moves between game instances: `/hop <instance>` stores a
//! cookie that says where the player is bound and sends them there. `/brought`
//! on the instance that they join says what the cookie held.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:ferry")]
#[derive(Default)]
struct Ferry {
    /// What the cookie of the last login held. The tests move one player.
    brought: Option<String>,
}

#[orewyn::handlers(id = "test:ferry")]
impl Ferry {
    #[orewyn::on("orewyn:player/login")]
    fn login(&mut self, _: &mut Ctx, ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        self.brought = ev
            .cookie("test:ferry")
            .map(|c| String::from_utf8_lossy(c).into_owned());
        Decisions::new()
    }

    /// What the cookie held that this instance read at the last login.
    #[orewyn::command("brought")]
    fn brought(&mut self, _: &mut Ctx, _: &Command) -> String {
        format!("brought [{}]", self.brought.as_deref().unwrap_or_default())
    }

    #[orewyn::command("hop <to:word>", needs_player)]
    fn hop(&mut self, ctx: &mut Ctx, cmd: &Command, to: &str) -> Result<(), Error> {
        ctx.store_cookie(cmd.player()?, "test:ferry", to.as_bytes())?;
        ctx.send_to_instance(cmd.player()?, to)
    }
}
