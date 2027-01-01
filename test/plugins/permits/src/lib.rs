//! `/permit` allows permissions to a player, `/forbid` denies them (a word that starts with `~`
//! is a regular expression) and `/judge` does both, `/as-me` runs a line for its sender,
//! `/as-me-apart` does so apart from the command,
//! `/as-me-later` a tick after it, `/as-me-function` runs a function for its sender, `/level` tells their operator level, `/may`
//! tells whether they have a permission,
//! `/announce` is heard by operators and `/stash` is for everyone, with a way for operators.
//! `/shout` needs a permission without a level, and `/listed` says what the list of permissions
//! has for a name. `/values` tells what the sender has of a family, `/knows` also says why a
//! name is refused, and `/day-ban` needs a name of a family.
#![no_std]

use orewyn::permissions::Permissions;
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Permits {
    /// The lines that `/as-me-later` runs when its timer is due.
    later: Vec<(orewyn::events::CommandSource, orewyn::prelude::String)>,
}

/// Sets the words of `names`, each with `add`, as all that the plugin says of the players.
fn set(
    ctx: &mut Ctx,
    who: &[PlayerHandle],
    names: &str,
    add: fn(&mut Permissions, &str, bool),
) -> Result<String, Error> {
    let mut permissions = Permissions::new();
    for name in names.split(' ').filter(|n| *n != "nothing") {
        match name.strip_prefix('~') {
            Some(expression) => add(&mut permissions, expression, true),
            None => add(&mut permissions, name, false),
        }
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
        set(ctx, who, names, |p, name, matching| {
            if matching {
                p.allow_matching(name);
            } else {
                p.allow(name);
            }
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
        set(ctx, who, names, |p, name, matching| {
            if matching {
                p.deny_matching(name);
            } else {
                p.deny(name);
            }
        })
    }

    /// Allows one name and denies another, both at once.
    #[orewyn::command("judge <who:players> <allowed:word> <denied:word>")]
    fn judge(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        allowed: &str,
        denied: &str,
    ) -> Result<String, Error> {
        let mut permissions = Permissions::new();
        permissions.allow(allowed);
        permissions.deny(denied);
        for player in who {
            ctx.set_permissions(*player, &permissions)?;
        }
        Ok(format!("set {denied}"))
    }

    /// Says that it changed something, which other operators hear.
    #[orewyn::command("announce")]
    fn announce(&mut self, ctx: &mut Ctx, cmd: &Command) {
        cmd.succeed(ctx, "Announced");
    }

    /// Runs a line as `execute run` does, at the level of its sender.
    #[orewyn::command("as-me <line:text>")]
    fn as_me(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
        cmd.run(ctx, source, line, 0)
    }

    /// Runs a line for its sender at level 2, and not as part of this command.
    #[orewyn::command("as-me-apart <line:text>")]
    fn as_me_apart(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let mut source = cmd.source().ok_or_else(|| Error::new("no source"))?.clone();
        source.level = 2;
        ctx.run_command(&source, line, 0)
    }

    /// Runs a function for its sender, as part of this command.
    #[orewyn::command("as-me-function <name:word>")]
    fn as_me_function(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<(), Error> {
        let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
        cmd.run_function(ctx, source, name, "", 0)
    }

    /// Runs `line` for its sender a tick after the command, and then says `ran`.
    #[orewyn::command("as-me-later <line:text>")]
    fn as_me_later(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let source = cmd.source().ok_or_else(|| Error::new("no source"))?.clone();
        self.later.push((source, line.into()));
        ctx.after("later", 1)
    }

    #[orewyn::timer]
    fn due(&mut self, ctx: &mut Ctx, _name: &str) -> Result<(), Error> {
        for (source, line) in core::mem::take(&mut self.later) {
            ctx.run_command(&source, &line, 0)?;
            ctx.send_message_for_all("ran")?;
        }
        Ok(())
    }

    /// A way for everyone and a way for operators with the same words.
    #[orewyn::command("stash <item:word>", alias = "hoard")]
    fn stash(&mut self, _ctx: &mut Ctx, _cmd: &Command, item: &str) -> String {
        format!("stashed {item}")
    }

    #[orewyn::command("stash <item:word> <count:int(1..64)>", level = 2)]
    fn stash_many(&mut self, _ctx: &mut Ctx, _cmd: &Command, item: &str, count: i32) -> String {
        format!("stashed {count} {item}")
    }

    /// For those who are allowed to, and no operator by itself.
    #[orewyn::command("shout", permission = "test:shout")]
    fn shout(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> &'static str {
        "shouted"
    }

    #[orewyn::command("listed <name:text>")]
    fn listed(&mut self, ctx: &mut Ctx, _cmd: &Command, name: &str) -> Result<String, Error> {
        let all = ctx.declared_permissions()?;
        let Some(p) = all.iter().find(|p| p.name == name) else {
            return Ok(format!("{name} is not listed"));
        };
        let level = p.level.map_or_else(|| "none".into(), |l| format!("{l}"));
        let plugin = p.plugin.as_deref().unwrap_or("orewyn");
        let family = if p.pattern { " family" } else { "" };
        Ok(format!("{plugin}{family} level {level}: {}", p.description))
    }

    /// For those who are allowed one name of a family.
    #[orewyn::command("day-ban", permission = "test:ban.1d")]
    fn day_ban(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> &'static str {
        "banned for a day"
    }

    #[orewyn::command("values <expression:text>", needs_player)]
    fn values(&mut self, ctx: &mut Ctx, cmd: &Command, expression: &str) -> Result<String, Error> {
        let v = ctx.permission_values(cmd.player()?, expression)?;
        let (allowed, denied) = (v.allowed.join(" "), v.denied.join(" "));
        let mut out = format!("all {}, allowed [{allowed}], denied [{denied}]", v.all);
        let (yes, no) = (v.allowed_matching.join(" "), v.denied_matching.join(" "));
        if !(yes.is_empty() && no.is_empty()) {
            out = format!("{out}, matching [{yes}] [{no}]");
        }
        Ok(out)
    }

    #[orewyn::command("knows <name:word>", needs_player)]
    fn knows(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<String, Error> {
        Ok(match ctx.has_permission(cmd.player()?, name) {
            Ok(may) => format!("knows {name}: {may}"),
            Err(_) => format!("{name} is not registered"),
        })
    }

    /// The sender's operator level, as plugins read it.
    #[orewyn::command("level", needs_player)]
    fn level(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<String, Error> {
        let level = ctx.operator_level(cmd.player()?)?;
        Ok(format!("level {level}"))
    }

    #[orewyn::command("may <name:word>", needs_player)]
    fn may(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<String, Error> {
        let may = ctx.has_permission(cmd.player()?, name)?;
        Ok(format!("may {may}"))
    }
}
