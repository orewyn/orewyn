//! The test plugin of plugin commands (milestone 0.2.4): one command for each
//! kind of argument, and the same name at two levels.

use orewyn::cmd::{Duration, Entity, Profile, Ran, Range};

use crate::{names, run_commands};
use orewyn::prelude::*;

/// Answers `warp`, `hello` and `kit`.
#[orewyn::plugin(id = "test:commands")]
pub(crate) struct Commands {
    /// The bases that `base add` has named.
    bases: Vec<String>,
    /// The tag, result and success of the last line that it ran.
    pub(crate) ran: Option<(u32, i32, bool)>,
    /// The tick of each answer since `burst`.
    answers: Vec<u64>,
    /// The runs of `tally`.
    tallies: u32,
}

#[orewyn::handlers(id = "test:commands")]
impl Commands {
    /// Goes to a place.
    #[orewyn::command("warp <place:red|blue>", permission = "test:warp")]
    fn warp(&mut self, _ctx: &mut Ctx, _cmd: &Command, place: &str) -> String {
        format!("warp {place}")
    }

    /// Says whether you may warp.
    #[orewyn::command("hello", needs_player)]
    fn hello(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<String, Error> {
        let may = ctx
            .has_permission(cmd.player()?, "test:warp")
            .unwrap_or_default();
        Ok(format!("hello {may}"))
    }

    /// Says the day of the lobby.
    #[orewyn::command("clock")]
    fn clock(&mut self, ctx: &mut Ctx, _cmd: &Command) -> String {
        let time = ctx.world("orewyn:lobby").and_then(|w| ctx.world_time(w));
        format!("day {}", time.map_or(0, |t| t / 24_000))
    }

    /// Shows what a kit is.
    #[orewyn::command("kit <name:word>")]
    fn show(&mut self, _ctx: &mut Ctx, _cmd: &Command, name: &str) -> String {
        format!("show {name}")
    }

    /// A word that is `*`, as vanilla's `random reset *` has.
    #[orewyn::command("kit reset *")]
    fn reset_all(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> &'static str {
        "reset all kits"
    }

    #[orewyn::command("kit list")]
    fn list(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> &'static str {
        "list of kits"
    }

    /// Words and choices with capitals, as vanilla's `team modify` has.
    #[orewyn::command("kit modify <team:word> friendlyFire <allowed:bool>")]
    fn friendly_fire(
        &mut self,
        _ctx: &mut Ctx,
        _cmd: &Command,
        team: &str,
        allowed: bool,
    ) -> String {
        format!("{team} friendlyFire {allowed}")
    }

    #[orewyn::command("kit modify <team:word> nametagVisibility <value:never|hideForOwnTeam>")]
    fn nametags(&mut self, _ctx: &mut Ctx, _cmd: &Command, team: &str, value: &str) -> String {
        format!("{team} nametagVisibility {value}")
    }

    #[orewyn::command("kit give <who:players> <count:int(1..64)> <loud:bool>", level = 2)]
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

    #[orewyn::command("base add <name:word>")]
    fn add_base(&mut self, _ctx: &mut Ctx, _cmd: &Command, name: &str) -> String {
        self.bases.push(name.to_owned());
        format!("added {name}")
    }

    #[orewyn::command("base go <place:word>")]
    fn base(&mut self, _ctx: &mut Ctx, _cmd: &Command, place: &str) -> String {
        format!("base {place}")
    }

    #[orewyn::suggests("base go <place:word>", "place")]
    fn bases(&mut self, _ctx: &mut Ctx, _at: &PlayerCommandSuggest) -> Vec<String> {
        self.bases.clone()
    }

    #[orewyn::command("measure <length:decimal(0..10)> <time:duration>")]
    fn measure(&mut self, _ctx: &mut Ctx, _cmd: &Command, length: f64, time: Duration) -> String {
        format!("measured {length} for {}ms", time.as_millis())
    }

    #[orewyn::command("name <item:item> <block:block> <world:world>")]
    fn name_them(
        &mut self,
        _ctx: &mut Ctx,
        _cmd: &Command,
        item: &str,
        block: &str,
        world: &str,
    ) -> String {
        format!("named {item} {block} {world}")
    }

    #[orewyn::command("who <all:entities> <one:offline_player>")]
    fn who(&mut self, _ctx: &mut Ctx, _cmd: &Command, all: &[Entity], one: Profile) -> String {
        let kinds: Vec<&str> = all.iter().map(|e| e.kind.as_str()).collect();
        let online = one.player.is_some();
        format!("who {kinds:?} {} {online}", one.name)
    }

    #[orewyn::command("named <who:offline_player>")]
    fn named(&mut self, _ctx: &mut Ctx, _cmd: &Command, who: &[Profile]) -> String {
        let mut names: Vec<&str> = who.iter().map(|p| p.name.as_str()).collect();
        names.sort_unstable();
        format!("named {}", names.join(", "))
    }

    #[orewyn::command("greet <one:player> <all:players>")]
    fn greet(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        one: PlayerHandle,
        all: &[PlayerHandle],
    ) -> Result<String, Error> {
        names::greet(ctx, one, all)
    }

    #[orewyn::command("census", alias = "roll")]
    fn census(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<String, Error> {
        names::census(ctx, cmd)
    }

    #[orewyn::command("whereis <who:word>")]
    fn find(&mut self, ctx: &mut Ctx, _cmd: &Command, who: &str) -> Result<String, Error> {
        names::find(ctx, who)
    }

    #[orewyn::command("hail [radius:int]")]
    fn shout(&mut self, ctx: &mut Ctx, cmd: &Command, radius: Option<i32>) -> Result<(), Error> {
        names::shout(ctx, cmd, radius)
    }

    #[orewyn::command("relocate <who:player> <world:world>")]
    fn send(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: PlayerHandle,
        world: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(world)?;
        ctx.move_player(who, world)
    }

    #[orewyn::command("maybe [count:int] [word:word]")]
    fn maybe(
        &mut self,
        _ctx: &mut Ctx,
        _cmd: &Command,
        count: Option<i32>,
        word: Option<&str>,
    ) -> String {
        format!("maybe {count:?} {word:?}")
    }

    #[orewyn::command("kit at <spot:position> <note:text>")]
    fn at(&mut self, _ctx: &mut Ctx, _cmd: &Command, spot: Vec3, note: String) -> Text {
        text!("at {} {} {}: {note}", spot.x, spot.y, spot.z).color("gold")
    }

    #[orewyn::command("view <who:player> <through:entities>")]
    fn view(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: PlayerHandle,
        through: &[Entity],
    ) -> Result<(), Error> {
        through
            .iter()
            .try_for_each(|one| ctx.spectate(who, one.uuid))
    }

    /// Makes a spectator and views through in one tick.
    #[orewyn::command("watch <who:player> <through:entities>")]
    fn watch(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        who: PlayerHandle,
        through: &[Entity],
    ) -> Result<(), Error> {
        ctx.set_game_mode(who, GameMode::Spectator)?;
        self.view(ctx, cmd, who, through)
    }

    #[orewyn::command("unview <who:player>")]
    fn unview(&mut self, ctx: &mut Ctx, _: &Command, who: PlayerHandle) -> Result<(), Error> {
        ctx.stop_spectating(who)
    }

    #[orewyn::command("distance <who:player> <chunks:int(2..32)>")]
    fn distance(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: PlayerHandle,
        chunks: i32,
    ) -> Result<(), Error> {
        ctx.set_view_distance(who, chunks.unsigned_abs())
    }

    #[orewyn::command("undistance <who:player>")]
    fn undistance(&mut self, ctx: &mut Ctx, _: &Command, who: PlayerHandle) -> Result<(), Error> {
        ctx.clear_view_distance(who)
    }

    #[orewyn::command("distanceof <who:player>")]
    fn distance_of(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: PlayerHandle,
    ) -> Result<String, Error> {
        Ok(format!("in force: {}", ctx.view_distance(who)?))
    }

    /// Says where it was run from, past the reply that a sign drops.
    #[orewyn::command("poke <at:position>", level = 2)]
    fn poke(&mut self, ctx: &mut Ctx, cmd: &Command, at: Vec3) -> Result<&'static str, Error> {
        let sign = cmd.sign.map(<[i32; 3]>::from);
        let said = format!("poke {sign:?} at {:?}", <[f64; 3]>::from(at));
        let _ = ctx.tell(cmd.player()?, &said);
        Ok("never heard from a sign")
    }

    /// Says what it got of the kinds that vanilla's commands take.
    #[orewyn::command(
        "kinds <at:block_pos> <column:column_pos> <spot:vec2> <turn:rotation> <yaw:angle> <range:int_range>"
    )]
    fn kinds(
        &mut self,
        _ctx: &mut Ctx,
        _cmd: &Command,
        at: BlockPos,
        column: [i32; 2],
        spot: [f64; 2],
        turn: Rotation,
        yaw: f64,
        range: Range,
    ) -> String {
        names::kinds(at.into(), column, spot, turn.into(), yaw, range)
    }

    #[orewyn::command(
        "names <effect:resource(mob_effect)> <thing:id> <quoted:string> <tag:nbt> <said:message>"
    )]
    fn names(
        &mut self,
        _ctx: &mut Ctx,
        _cmd: &Command,
        effect: &str,
        thing: &str,
        quoted: &str,
        tag: &str,
        said: &str,
    ) -> String {
        format!("{effect} {thing} [{quoted}] {tag} {said}")
    }

    /// Takes the place of the built-in `msg`, whose aliases it gets.
    #[orewyn::command("msg <who:players> <what:message>")]
    fn whisper(
        &mut self,
        _ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        what: &str,
    ) -> String {
        format!("{} heard {what}", who.len())
    }

    /// Says who runs it and where.
    /// Takes the place of the built-in `version`.
    #[orewyn::command("version")]
    fn version(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> String {
        "a plugin's version".to_owned()
    }

    #[orewyn::command("whoami")]
    fn whoami(&mut self, _ctx: &mut Ctx, cmd: &Command) -> String {
        names::whoami(cmd)
    }

    /// Puts stone at a point.
    #[orewyn::command("mark <at:position>")]
    fn mark(&mut self, ctx: &mut Ctx, cmd: &Command, at: Vec3) -> Result<(), Error> {
        names::mark(ctx, cmd, at)
    }

    /// Gives its argument as its result.
    #[orewyn::command("score <value:int>")]
    fn score(&mut self, ctx: &mut Ctx, cmd: &Command, value: i32) -> String {
        cmd.set_result(ctx, value);
        format!("scored {value}")
    }

    #[orewyn::command("fail")]
    fn fail(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> Result<(), &'static str> {
        Err("it failed")
    }

    #[orewyn::command("rerun <line:text>")]
    fn rerun(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        run_commands::rerun(ctx, cmd, line)
    }

    #[orewyn::command("each <who:entities> <line:text>")]
    fn each(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        who: &[Entity],
        line: &str,
    ) -> Result<(), Error> {
        run_commands::each(ctx, cmd, who, line)
    }

    /// Runs itself for ever, which the instance bounds.
    #[orewyn::command("forever")]
    fn forever(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        run_commands::rerun(ctx, cmd, "forever")
    }

    #[orewyn::command("ran")]
    fn ran(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> String {
        format!("{:?}", self.ran)
    }

    /// Runs `lines` lines that each give an answer.
    #[orewyn::command("burst <lines:int>")]
    fn burst(&mut self, ctx: &mut Ctx, cmd: &Command, lines: i32) -> Result<(), Error> {
        self.answers.clear();
        (0..lines).try_for_each(|_| run_commands::rerun(ctx, cmd, "time query gametime"))
    }

    /// The answers since `burst`, and the ticks that they came in.
    #[orewyn::command("bursts")]
    fn bursts(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> String {
        let count = self.answers.len();
        let mut ticks = self.answers.clone();
        ticks.dedup();
        format!("{count} answers in {} ticks", ticks.len())
    }

    /// Runs `lines` lines that each run a plugin command and want no answer.
    #[orewyn::command("flurry <lines:int>")]
    fn flurry(&mut self, ctx: &mut Ctx, cmd: &Command, lines: i32) -> Result<(), Error> {
        (0..lines).try_for_each(|_| run_commands::unanswered(ctx, cmd, "tally"))
    }

    #[orewyn::command("tally")]
    fn tally(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> &'static str {
        self.tallies += 1;
        "tallied one"
    }

    #[orewyn::command("tallied")]
    fn tallied(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> String {
        format!("{} tallied", self.tallies)
    }

    #[orewyn::command_ran]
    fn answered(&mut self, ctx: &mut Ctx, ran: &Ran) {
        self.answers.push(ctx.tick());
        self.ran = Some(run_commands::answered(ctx, ran));
    }

    /// Says each `custom` click.
    #[orewyn::react("orewyn:player/custom-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerCustomClick>) {
        let c = &r.event;
        let sign = c.sign.map(<[i32; 3]>::from);
        let said = format!("custom {} {:?} {sign:?}", c.id, c.payload);
        let _ = ctx.tell(c.player, &said);
    }
}
