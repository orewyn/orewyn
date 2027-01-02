//! `function` and `return` as a plugin provides them, and `/port-title <part>`,
//! `/port-recipe <change> <id>`, `/port-dialog`, `/port-test <test>` and `/port-run <line>`, which make the
//! calls that `/title`, `/recipe`, `/dialog` and `/test` need and tell every player what
//! they got.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::ToString;

use orewyn::cmd::Ran;
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Ports;

/// Tells everyone, since a function's command has nobody to answer.
fn tell(ctx: &mut Ctx, text: &str) -> Result<(), Error> {
    for player in ctx.online_players()? {
        ctx.tell(player, text)?;
    }
    Ok(())
}

#[orewyn::handlers]
impl Ports {
    #[orewyn::command("function <name:word>")]
    fn function(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<(), Error> {
        let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
        cmd.run_function(ctx, source, name, "", 0)
    }

    #[orewyn::command("return <value:int>")]
    fn end(&mut self, ctx: &mut Ctx, _cmd: &Command, value: i32) -> Result<(), Error> {
        ctx.end_function(value)
    }

    #[orewyn::command("return run <command:text>")]
    fn end_with(&mut self, ctx: &mut Ctx, cmd: &Command, command: &str) -> Result<(), Error> {
        let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
        cmd.return_run(ctx, source, command)
    }

    #[orewyn::command("port-title <part:parts|hide|reset>")]
    fn title(&mut self, ctx: &mut Ctx, cmd: &Command, part: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        match part {
            // Each on its own, in the order in which a client needs them.
            "parts" => {
                ctx.set_title_times(player, [20, 40, 5])?;
                ctx.set_subtitle(player, "below")?;
                ctx.set_title(player, "Big")
            }
            "hide" => ctx.hide_title(player),
            _ => ctx.clear_title(player),
        }
    }

    #[orewyn::command("port-tilt <direction:int>")]
    fn tilt(&mut self, ctx: &mut Ctx, cmd: &Command, direction: i32) -> Result<(), Error> {
        let direction = f32::from(i16::try_from(direction).unwrap_or_default());
        ctx.show_hurt_tilt(cmd.player()?, direction)
    }

    #[orewyn::command("port-totem <item:text>")]
    fn totem(&mut self, ctx: &mut Ctx, cmd: &Command, item: &str) -> Result<(), Error> {
        let shown = ctx.show_totem(cmd.player()?, item);
        tell(ctx, if shown.is_ok() { "shown" } else { "no such item" })
    }

    #[orewyn::command("port-recipe <change:give|take> <id:text>")]
    fn recipe(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        change: &str,
        id: &str,
    ) -> Result<(), Error> {
        let player = cmd.player()?;
        let count = if change == "give" {
            let count = ctx.recipes_to_give(player, id)?;
            ctx.give_recipe(player, id)?;
            count
        } else {
            let count = ctx.recipes_to_take(player, id)?;
            ctx.take_recipe(player, id)?;
            count
        };
        tell(ctx, &format!("{change} {count}"))
    }

    #[orewyn::command("port-run <line:text>")]
    fn run(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
        cmd.run(ctx, source, line, 1)
    }

    #[orewyn::command_ran]
    fn ran(&mut self, ctx: &mut Ctx, ran: &Ran) -> Result<(), Error> {
        tell(ctx, &format!("ran {}", ran.result))
    }

    #[orewyn::command("port-dialog")]
    fn dialog(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.close_any_dialog(cmd.player()?)
    }

    #[orewyn::command("port-test <test:text>")]
    fn test(&mut self, ctx: &mut Ctx, cmd: &Command, test: &str) -> Result<(), Error> {
        let world = ctx.world(cmd.world())?;
        let checked = ctx.check_test(world, [0, 64, 0], test);
        let why = checked.map_or_else(|e| e.message().to_string(), |()| "would start".into());
        let environment = ctx.in_test_environment()?;
        tell(ctx, &format!("test {environment} {why}"))
    }
}
