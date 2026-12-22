//! The test plugin of plugin commands (milestone 0.2.4): one command for each
//! kind of argument, and the same name at two levels.

use loam::prelude::*;

/// Answers `warp`, `hello` and `kit`.
#[loam::plugin(id = "test:commands")]
pub(crate) struct Commands;

#[loam::handlers(id = "test:commands")]
impl Commands {
    /// Goes to a place.
    #[loam::command("warp <place:red|blue>", permission = "test:warp")]
    fn warp(&mut self, _ctx: &mut Ctx, _cmd: &Command, place: &str) -> String {
        format!("warp {place}")
    }

    /// Says whether you may warp.
    #[loam::command("hello")]
    fn hello(&mut self, ctx: &mut Ctx, cmd: &Command) -> String {
        let may = ctx
            .has_permission(cmd.sender, "test:warp")
            .unwrap_or_default();
        format!("hello {may}")
    }

    /// Says the day of the lobby.
    #[loam::command("clock")]
    fn clock(&mut self, ctx: &mut Ctx, _cmd: &Command) -> String {
        let time = ctx.world("loam:lobby").and_then(|w| ctx.world_time(w));
        format!("day {}", time.map_or(0, |t| t / 24_000))
    }

    /// Shows what a kit is.
    #[loam::command("kit <name:word>")]
    fn show(&mut self, _ctx: &mut Ctx, _cmd: &Command, name: &str) -> String {
        format!("show {name}")
    }

    #[loam::command("kit list")]
    fn list(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> &'static str {
        "list of kits"
    }

    #[loam::command("kit give <who:players> <count:int(1..64)> <loud:bool>", level = 2)]
    fn give(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        who: &[PlayerHandle],
        count: i32,
        loud: bool,
    ) -> Result<(), &'static str> {
        cmd.reply(ctx, format!("give {} {count} {loud}", who.len()));
        Err("nothing to give")
    }

    #[loam::command("kit at <spot:position> <note:text>")]
    fn at(&mut self, _ctx: &mut Ctx, _cmd: &Command, spot: [f64; 3], note: String) -> Text {
        text!("at {} {} {}: {note}", spot[0], spot[1], spot[2]).color("gold")
    }
}
