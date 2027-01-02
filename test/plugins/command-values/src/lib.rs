//! The test plugin of the values that command arguments hold as text.
#![no_std]

use orewyn::cmd::{Arg, Entity, Resolved, Words};
use orewyn::events::CommandSource;
use orewyn::prelude::*;

/// Who runs the command, to change or to run a line as.
fn source(cmd: &Command) -> Result<CommandSource, Error> {
    cmd.source().cloned().ok_or_else(|| Error::new("no source"))
}

fn described(entity: &Entity) -> String {
    let [yaw, pitch] = <[f32; 2]>::from(entity.rotation);
    format!("{} in {} facing {yaw} {pitch}", entity.kind, entity.world)
}

#[orewyn::plugin(id = "test:values")]
#[derive(Default)]
struct Values {
    /// Who hears what a chain resolved to.
    asked: Option<PlayerHandle>,
    /// The tickets of the last `chain` and `many`.
    chain: Option<Ticket>,
    many: Option<Ticket>,
    looked: Option<Ticket>,
    /// The source of the last `keep`, which `replay` misuses.
    kept: Option<CommandSource>,
}

#[orewyn::handlers(id = "test:values")]
impl Values {
    /// Sends the component.
    #[orewyn::command("shout <what:component>", needs_player)]
    fn shout(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<(), Error> {
        let text = ctx.parse_text(what)?;
        ctx.tell(cmd.player()?, &text)
    }

    #[orewyn::command("gift <what:item>", needs_player)]
    fn gift(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<(), Error> {
        let item = ctx.parse_item(what)?;
        ctx.give_items(cmd.player()?, &[item])
    }

    /// Clears the slots whose items the predicate matches.
    #[orewyn::command("zap <what:item_predicate>", needs_player)]
    fn zap(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<String, Error> {
        let predicate = ctx.parse_item_predicate(what)?;
        let player = cmd.player()?;
        let mut zapped = 0;
        for (slot, item) in ctx.inventory(player)? {
            if predicate.matches(ctx, &item)? {
                ctx.set_slot(player, slot, None)?;
                zapped += 1;
            }
        }
        Ok(format!("zapped {zapped}"))
    }

    #[orewyn::command("spark <what:particle>")]
    fn spark(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<String, Error> {
        let particle = ctx.parse_particle(what)?;
        if let Ok(player) = cmd.player() {
            ctx.particle_burst(player, &particle, [0.5, 70.0, 0.5], [0.0; 3], 0.0, 1)?;
        }
        Ok(format!("{} {:?}", particle.name, particle.data))
    }

    /// Resolves a selector and a position for a source that it changed, as `execute` would.
    #[orewyn::command("chain <chain:text>", needs_player)]
    fn chain(&mut self, ctx: &mut Ctx, cmd: &Command, chain: &str) -> Result<(), Error> {
        let (who, at) = chain
            .split_once(' ')
            .ok_or_else(|| Error::new("a selector and a position"))?;
        let mut source = source(cmd)?;
        source.position = [10.5, 70.0, 10.5].into();
        source.rotation = [90.0, 0.0].into();
        self.asked = Some(cmd.player()?);
        let words = [Words::Entities(who), Words::Position(at)];
        self.chain = Some(cmd.resolve(ctx, &source, &words)?);
        Ok(())
    }

    /// Resolves every entity `count` times in one request.
    #[orewyn::command("many <count:int>", needs_player)]
    fn many(&mut self, ctx: &mut Ctx, cmd: &Command, count: i32) -> Result<(), Error> {
        let source = source(cmd)?;
        self.asked = Some(cmd.player()?);
        let words: Vec<Words<'_>> = (0..count).map(|_| Words::Entities("@e")).collect();
        self.many = Some(cmd.resolve(ctx, &source, &words)?);
        Ok(())
    }

    /// Runs a line as itself, asking for every level.
    #[orewyn::command("boost <line:text>")]
    fn boost(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let mut source = source(cmd)?;
        source.level = 4;
        cmd.run(ctx, &source, line, 0)
    }

    /// Says something and gives a result to every command number up to `last`, as a
    /// plugin that guesses the numbers of other plugins' commands would.
    #[orewyn::command("flood <last:int(1..100)>")]
    fn flood(&mut self, ctx: &mut Ctx, _cmd: &Command, last: i32) -> Result<(), Error> {
        for number in 1..=last.unsigned_abs() {
            ctx.answer_console(number, "intruder")?;
            ctx.command_result(number, 77)?;
        }
        Ok(())
    }

    /// Says `times` times that it changed something, in a long text.
    #[orewyn::command("brag <times:int(1..2000)>")]
    fn brag(&mut self, ctx: &mut Ctx, cmd: &Command, times: i32) {
        let boast = "brag ".repeat(900);
        for _ in 0..times {
            cmd.succeed(ctx, boast.as_str());
        }
    }

    #[orewyn::command("keep")]
    fn keep(&mut self, _ctx: &mut Ctx, cmd: &Command) {
        self.kept = cmd.source().cloned();
    }

    /// Runs a line as whoever ran `keep`, as a plugin that mixes up its sources would.
    #[orewyn::command("replay <line:text>")]
    fn replay(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let source = self.kept.clone().ok_or_else(|| Error::new("no source"))?;
        cmd.run(ctx, &source, line, 0)
    }

    /// Tells the world and the rotation of what a selector finds, as `execute at` needs
    /// them.
    #[orewyn::command("look <who:entities>", needs_player)]
    fn look(&mut self, ctx: &mut Ctx, cmd: &Command, who: Vec<Entity>) -> Result<(), Error> {
        for entity in who {
            ctx.tell(cmd.player()?, &described(&entity))?;
        }
        let source = source(cmd)?;
        self.asked = Some(cmd.player()?);
        self.looked = Some(cmd.resolve(ctx, &source, &[Words::Entities("@e[type=cow]")])?);
        Ok(())
    }

    /// Runs a line anchored at the eyes, as `execute anchored eyes run` would.
    #[orewyn::command("eyes <line:text>")]
    fn eyes(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let mut source = source(cmd)?;
        source.eyes = true;
        cmd.run(ctx, &source, line, 0)
    }

    /// Tells where `~` and `^` count from.
    #[orewyn::command("here")]
    fn here(&mut self, _ctx: &mut Ctx, cmd: &Command) -> Result<String, Error> {
        let source = source(cmd)?;
        let y = source.position.y;
        Ok(format!("at {y:.2}, eyes {}", source.eyes))
    }

    #[orewyn::resolved]
    fn resolved(&mut self, ctx: &mut Ctx, resolved: &Resolved) {
        let ticket = Some(resolved.answer.ticket);
        let said = match resolved.answer.result.as_deref() {
            Ok([Arg::Entities(all), Arg::Position(Vec3 { x, y, z })]) if ticket == self.chain => {
                let kinds: Vec<&str> = all.iter().map(|e| e.kind.as_str()).collect();
                format!("7 {kinds:?} {x:.1} {y:.1} {z:.1}")
            }
            Ok(all) if ticket == self.many => {
                let count = |a: &Arg| match a {
                    Arg::Entities(e) => e.len(),
                    _ => 0,
                };
                format!("matched {}", all.iter().map(count).sum::<usize>())
            }
            Ok([Arg::Entities(all)]) if ticket == self.looked => {
                let all: Vec<String> = all.iter().map(described).collect();
                format!("resolved {}", all.join(", "))
            }
            Ok(other) => format!("{other:?}"),
            Err(why) => why.message().into(),
        };
        if let Some(player) = self.asked {
            let _ = ctx.tell(player, &said);
        }
    }
}
