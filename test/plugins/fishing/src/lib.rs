//! A plugin that runs fishing by itself: it watches the bobbers, puts bites on lines and
//! rolls the catch (issue #1605).
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:fishing")]
#[derive(Default)]
struct Fishing {
    cast: u32,
    removed: u32,
}

/// The world of the test.
const WORLD: &str = "orewyn:world";

fn is_bobber(event: &WorldEvent) -> bool {
    let entity = event.entity.as_ref();
    entity.is_some_and(|e| e.kind == "fishing_bobber")
}

#[orewyn::handlers(id = "test:fishing")]
impl Fishing {
    #[orewyn::on_world("orewyn:world/entity-spawned")]
    fn spawned(&mut self, _: &mut Ctx, event: &WorldEvent) {
        self.cast += u32::from(is_bobber(event));
    }

    #[orewyn::on_world("orewyn:world/entity-removed")]
    fn gone(&mut self, _: &mut Ctx, event: &WorldEvent) {
        self.removed += u32::from(is_bobber(event));
    }

    #[orewyn::command("line", needs_player)]
    fn line(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let text = match ctx.fishing_line(player)? {
            None => "line none".to_owned(),
            Some(l) => format!(
                "line lure={} luck={} wet={} still={} biting={}",
                l.lure,
                l.luck,
                l.water_depth > 0.0,
                l.velocity.x.abs() < 0.05,
                l.biting
            ),
        };
        ctx.tell(player, &text)?;
        ctx.tell(
            player,
            &format!("cast {} removed {}", self.cast, self.removed),
        )
    }

    #[orewyn::command("bait", needs_player)]
    fn bait(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let Some(line) = ctx.fishing_line(player)? else {
            return ctx.tell(player, "no line");
        };
        let rod = ctx
            .inventory(player)?
            .into_iter()
            .find(|(slot, _)| *slot == 36);
        let world = ctx.world(WORLD)?;
        let rolled = ctx.roll_fishing(
            world,
            "minecraft:gameplay/fishing",
            rod.as_ref().map(|(_, item)| item),
            line.luck.cast_signed(),
            true,
            line.position,
        )?;
        ctx.tell(player, &format!("rolled {}", rolled.len()))?;
        let catch = [
            Item::new("minecraft:cod"),
            Item::new("minecraft:diamond").name(Text::plain("Prize")),
        ];
        ctx.bite(player, &catch, 7, 5)
    }

    #[orewyn::command("slack", needs_player)]
    fn slack(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.end_bite(cmd.player()?)
    }

    #[orewyn::command("earned", needs_player)]
    fn earned(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let done = ctx
            .advancement(player, "minecraft:husbandry/fishy_business")?
            .done;
        let caught = ctx.statistic(player, StatKind::Custom, "fish_caught")?;
        ctx.tell(player, &format!("earned {done} {caught}"))
    }

    #[orewyn::command("probe", needs_player)]
    fn probe(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world(WORLD)?;
        let stone = ctx.block_state("minecraft:stone")?;
        let water = ctx.block_state("minecraft:water")?;
        let boxes = [
            ctx.has_collision(world, stone)?,
            ctx.has_collision(world, water)?,
        ];
        ctx.tell(player, &format!("boxes {} {}", boxes[0], boxes[1]))?;
        let rain = ctx.rains_at(world, &[[0, 70, 0], [0, 40, 0]])?;
        ctx.tell(player, &format!("rain {} {}", rain[0], rain[1]))
    }
}
