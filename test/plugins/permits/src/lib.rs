//! `/permit` allows permissions to a player, `/forbid` denies them, `/as-me` runs a line for
//! its sender and `/may` tells whether they have a permission.
#![no_std]

use orewyn::permissions::Permissions;
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Permits;

/// Sets the words of `names`, each with `add`, as all that the plugin says of the players.
fn set(
    ctx: &mut Ctx,
    who: &[PlayerHandle],
    names: &str,
    add: fn(&mut Permissions, &str),
) -> Result<String, Error> {
    let mut permissions = Permissions::new();
    for name in names.split(' ').filter(|n| *n != "nothing") {
        add(&mut permissions, name);
    }
    for player in who {
        ctx.set_permissions(*player, &permissions)?;
    }
    Ok(format!("set {names}"))
}

#[orewyn::handlers]
impl Permits {
    /// It has nothing to say of a player until somebody asks it.
    #[orewyn::on_world("orewyn:world/permissions-wanted")]
    fn wanted(&mut self, ctx: &mut Ctx, event: &WorldEvent) -> Result<(), Error> {
        ctx.set_permissions(event.player, &Permissions::new())
    }

    #[orewyn::command("permit <who:players> <names:text>")]
    fn permit(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        names: &str,
    ) -> Result<String, Error> {
        set(ctx, who, names, |p, name| {
            p.allow(name);
        })
    }

    #[orewyn::command("forbid <who:players> <names:text>")]
    fn forbid(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        names: &str,
    ) -> Result<String, Error> {
        set(ctx, who, names, |p, name| {
            p.deny(name);
        })
    }

    /// Runs a line as `execute run` does, at the level of its sender.
    #[orewyn::command("as-me <line:text>")]
    fn as_me(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
        cmd.run(ctx, source, line, 0)
    }

    #[orewyn::command("may <name:word>", needs_player)]
    fn may(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<String, Error> {
        let may = ctx.has_permission(cmd.player()?, name)?;
        Ok(format!("may {may}"))
    }
}
