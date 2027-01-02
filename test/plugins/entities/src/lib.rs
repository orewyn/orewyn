//! The test plugin of `host:entities`: it says to the second player what each
//! call and event did, while the first watches.
#![no_std]

extern crate alloc;

mod any;
mod clouds;
mod displays;
mod leash;
mod made;
mod placed;
mod riding;

use orewyn::entities::EntityData;
use orewyn::prelude::*;

const AT: [f64; 3] = [2.5, 64.0, 0.5];
const MOVED: [f64; 3] = [2.5, 64.0, 3.5];
/// Where `stand boom` spawns.
const LATE: [f64; 3] = [2.5, 64.0, 6.5];

/// The second player, their world and the tick of their arrival.
type Scene = (PlayerHandle, WorldHandle, u64);

/// Spawns an armour stand when the second player joins, then marks it, reads
/// it, moves it, unmarks it and removes it.
#[orewyn::plugin(id = "test:entities")]
#[derive(Default)]
pub struct Stand {
    joined: u32,
    scene: Option<Scene>,
    /// The third player, who sees the displays.
    displays: Option<Scene>,
    seen_in_query: bool,
    /// Where `springs` looks for what happy ghasts hold, in this world.
    springs: Option<WorldHandle>,
}

fn said<T>(result: Result<T, Error>) -> String {
    result.map_or_else(|e| e.message().to_owned(), |_| "ok".to_owned())
}

fn read(ctx: &mut Ctx, world: WorldHandle) -> String {
    let state = ctx.entity(world, 1);
    let mark = ctx.entity_component(world, 1, "test:mark");
    match (state, mark) {
        (Ok(Some(s)), Ok(mark)) => {
            let (position, rotation) = (<[f64; 3]>::from(s.position), <[f32; 2]>::from(s.rotation));
            format!("read {} {position:?} {rotation:?} {mark:?}", s.kind)
        }
        (Ok(None), Ok(mark)) => format!("read nothing {mark:?}"),
        other => format!("read failed {other:?}"),
    }
}

/// The calls that the host refuses.
fn refused(ctx: &mut Ctx, world: WorldHandle) -> [String; 5] {
    [
        said(ctx.spawn_entity(world, 2, "player", AT, [0.0, 0.0])),
        said(ctx.spawn_entity(world, 1, "pig", AT, [0.0, 0.0])),
        said(ctx.teleport_entity(world, 9, AT, [0.0, 0.0])),
        said(ctx.attach_component(world, 1, "test:other", &[0; 4])),
        said(ctx.attach_component(world, 1, "test:mark", &[0; 3])),
    ]
}

impl Stand {
    fn start(&mut self, ctx: &mut Ctx, player: PlayerHandle, world: WorldHandle) {
        let spawned = ctx.spawn_entity(world, 1, "minecraft:armor_stand", AT, [90.0, 0.0]);
        let _ = ctx.tell(player, &format!("spawn {}", said(spawned)));
        let marked = ctx.attach_component(world, 1, "test:mark", &[1, 2, 3, 4]);
        let _ = ctx.tell(player, &format!("attach {}", said(marked)));
        for why in refused(ctx, world) {
            let _ = ctx.tell(player, &why);
        }
        self.scene = Some((player, world, ctx.tick()));
    }

    fn happened(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let (Some((player, ..)), Some(e)) = (self.scene, &event.entity) else {
            return;
        };
        let line = format!(
            "{} {} {} {} {:?}",
            event.kind.event_name(),
            e.kind,
            e.plugin,
            e.number,
            <[f64; 3]>::from(e.position)
        );
        let _ = ctx.tell(player, &line);
    }
}

#[orewyn::handlers(id = "test:entities")]
impl Stand {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !event.other_world.is_empty() {
            return;
        }
        self.joined += 1;
        match (self.joined, ctx.world(&event.world)) {
            (2, Ok(world)) => self.start(ctx, event.player, world),
            (3, Ok(world)) => {
                displays::show(ctx, event.player, world);
                self.displays = Some((event.player, world, ctx.tick()));
            }
            _ => {}
        }
    }

    #[orewyn::on_world("orewyn:world/entity-spawned")]
    fn spawned(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.happened(ctx, event);
    }

    #[orewyn::on_world("orewyn:world/entity-removed")]
    fn removed(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.happened(ctx, event);
    }

    /// Spawns a marked entity that stays, for the test of a restart.
    #[orewyn::command("stand keep")]
    fn keep(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world("orewyn:world")?;
        ctx.spawn_entity(world, 7, "text_display", AT, [90.0, 0.0])?;
        ctx.describe_entity(world, 7, &EntityData::new().text(&text!("Kept")))?;
        ctx.attach_component(world, 7, "test:mark", &[7, 0, 0, 7])?;
        ctx.tell(player, "kept")
    }

    /// Says what is read of that entity.
    #[orewyn::command("stand kept")]
    fn kept(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world("orewyn:world")?;
        let state = ctx.entity(world, 7)?.map(|s| {
            let position = <[f64; 3]>::from(s.position);
            (s.kind, position, <[f32; 2]>::from(s.rotation))
        });
        let mark = ctx.entity_component(world, 7, "test:mark")?;
        ctx.tell(player, &format!("kept {state:?} {mark:?}"))
    }

    /// Spawns an entity, then traps.
    #[orewyn::command("stand boom")]
    fn boom(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let Some((_, world, _)) = self.scene else {
            return Ok(());
        };
        ctx.spawn_entity(world, 3, "minecraft:armor_stand", LATE, [0.0, 0.0])?;
        panic!("a trap after the spawn of an entity")
    }

    #[orewyn::command("any <what:string> <who:entities>")]
    fn any(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        what: &str,
        who: &[orewyn::cmd::Entity],
    ) -> Result<(), Error> {
        who.iter().try_for_each(|one| any::act(ctx, what, one))
    }

    #[orewyn::command("tie <who:entities> <to:entities>")]
    fn tie(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
        to: &[orewyn::cmd::Entity],
    ) -> Result<(), Error> {
        leash::tie(ctx, who, to, &[])
    }

    #[orewyn::command("tie-for <by:entities> <who:entities> <to:entities>")]
    fn tie_for(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        by: &[orewyn::cmd::Entity],
        who: &[orewyn::cmd::Entity],
        to: &[orewyn::cmd::Entity],
    ) -> Result<(), Error> {
        leash::tie(ctx, who, to, by)
    }

    #[orewyn::command("leads <who:entities>")]
    fn leads(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
    ) -> Result<(), Error> {
        leash::leads(ctx, who)
    }

    #[orewyn::command("lengths <who:entities> <to:entities> <snap:int> <elastic:int>")]
    fn lengths(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
        to: &[orewyn::cmd::Entity],
        snap: i32,
        elastic: i32,
    ) -> Result<(), Error> {
        let blocks = |n: i32| u16::try_from(n).map_or(0.0, f32::from);
        leash::lengths(ctx, who, to, (blocks(snap), blocks(elastic)))
    }

    #[orewyn::command("springs")]
    fn springs(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        self.springs = Some(ctx.world("orewyn:world")?);
        Ok(())
    }

    #[orewyn::command("seat <who:entities> <on:entities>")]
    fn seat(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
        on: &[orewyn::cmd::Entity],
    ) -> Result<(), Error> {
        let Some(vehicle) = on.first() else {
            return Ok(());
        };
        who.iter()
            .try_for_each(|one| ctx.mount_any(one.uuid, vehicle.uuid))
    }

    #[orewyn::command("cart")]
    fn cart(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        ctx.spawn_minecart(world, "minecart", [2.5, 63.0, 0.5])
    }

    #[orewyn::command("riding <who:entities>")]
    fn riding(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
    ) -> Result<(), Error> {
        riding::tell(ctx, who)
    }

    #[orewyn::command("board <who:entities> <kind:string>")]
    fn board(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
        kind: &str,
    ) -> Result<(), Error> {
        placed::board(ctx, who, kind)
    }

    #[orewyn::command("hit-at <who:entities> <amount:decimal> <x:decimal>")]
    fn hit_at(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
        amount: f64,
        x: f64,
    ) -> Result<(), Error> {
        let at = [x, 63.0, 0.5];
        who.iter()
            .try_for_each(|one| ctx.damage_any_at(one.uuid, "mob_attack", amount as f32, at))
    }

    #[orewyn::command("hit-by <who:entities> <amount:decimal> <by:entities> <cause:entities>")]
    fn hit_by(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
        amount: f64,
        by: &[orewyn::cmd::Entity],
        cause: &[orewyn::cmd::Entity],
    ) -> Result<(), Error> {
        let (Some(by), Some(cause)) = (by.first(), cause.first()) else {
            return Ok(());
        };
        who.iter().try_for_each(|one| {
            let (by, cause) = (by.uuid, Some(cause.uuid));
            ctx.damage_any_by(one.uuid, "mob_attack", amount as f32, by, cause)
        })
    }

    #[orewyn::command("stand placed")]
    fn placed(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        placed::list(ctx, cmd.player()?)
    }

    #[orewyn::command("stand decorate")]
    fn decorate(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        placed::decorate(ctx, cmd.player()?)
    }

    #[orewyn::command("stand lock")]
    fn lock(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        placed::lock(ctx, cmd.player()?)
    }

    #[orewyn::command("stand mark")]
    fn mark(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        placed::mark(ctx, cmd.player()?)
    }

    #[orewyn::command("stand strip")]
    fn strip(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        placed::strip(ctx, cmd.player()?)
    }

    #[orewyn::command("cushion place")]
    fn cushion(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        placed::cushion(ctx, cmd.player()?)
    }

    #[orewyn::command("cushion <what:string>")]
    fn cushions(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<(), Error> {
        placed::cushions(ctx, cmd.player()?, what)
    }

    #[orewyn::react("orewyn:player/attack")]
    fn attacked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerAttack>) {
        placed::reached(ctx, r.event.player, "attack", &r.event.target);
    }

    #[orewyn::react("orewyn:player/interact-entity")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerInteractEntity>) {
        placed::reached(ctx, r.event.player, "use", &r.event.target);
    }

    #[orewyn::command("made twice")]
    fn twice(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        made::twice(ctx)
    }

    #[orewyn::command("clouds list")]
    fn clouds(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        clouds::list(ctx, cmd.player()?)
    }

    #[orewyn::command("clouds shrink")]
    fn shrink_clouds(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        clouds::resize(ctx, cmd.player()?, 1.5)
    }

    #[orewyn::command("clouds end")]
    fn end_clouds(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        clouds::resize(ctx, cmd.player()?, 0.0)
    }

    #[orewyn::command("made build")]
    fn build(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        made::build(ctx, cmd.player()?)
    }

    #[orewyn::command("made spawn")]
    fn make(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        made::spawn(ctx, cmd.player()?)
    }

    #[orewyn::command("made named")]
    fn named(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        made::named(ctx, cmd.player()?)
    }

    #[orewyn::command("made guard")]
    fn guard(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        made::guard(ctx, cmd.player()?)
    }

    #[orewyn::command("made orbs")]
    fn orbs(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        made::orbs(ctx, cmd.player()?, cmd.position())
    }

    #[orewyn::command("made found")]
    fn found(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        made::found(ctx, cmd.player()?)
    }

    #[orewyn::command("made act")]
    fn act(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        made::act(ctx, cmd.player()?)
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        if let Some(world) = self.springs
            && let Err(e) = leash::springs(ctx, world, AT)
        {
            ctx.info(e.message());
        }
        if let Some((player, world, at)) = self.displays
            && ctx.tick().saturating_sub(at) == 10
        {
            displays::change(ctx, player, world);
        }
        let Some((player, world, at)) = self.scene else {
            return;
        };
        let marked = ctx.query("marked").map_or(0, |q| q.players().count());
        if marked == 1 && !self.seen_in_query {
            self.seen_in_query = true;
            let _ = ctx.tell(player, "the query has the entity");
        }
        match ctx.tick().saturating_sub(at) {
            10 => {
                let line = read(ctx, world);
                let _ = ctx.tell(player, &line);
                let moved = ctx.teleport_entity(world, 1, MOVED, [180.0, 0.0]);
                let _ = ctx.tell(player, &format!("teleport {}", said(moved)));
            }
            15 => {
                let gone = ctx.detach_component(world, 1, "test:mark");
                let _ = ctx.tell(player, &format!("detach {}", said(gone)));
            }
            20 => {
                let line = read(ctx, world);
                let _ = ctx.tell(player, &line);
                let gone = ctx.remove_entity(world, 1);
                let _ = ctx.tell(player, &format!("remove {}", said(gone)));
            }
            25 => {
                let line = read(ctx, world);
                let _ = ctx.tell(player, &line);
            }
            _ => {}
        }
    }
}
