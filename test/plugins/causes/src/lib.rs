//! `/setup` puts the blocks, `/cause` causes one of everything that `host:blocks/write`
//! causes, and `/look` tells what became of the blocks and which events came. `/repeat`
//! puts a repeater with a tick on its way, `/copy` copies both, and `/repeaters` tells the
//! ticks that wait and the two states. `/blink` changes one block on two ticks in a row, and
//! `/carry` writes what a moving block holds.
#![no_std]

use orewyn::blocks::{BlockEntity, Explosion, ScheduledTick};
use orewyn::prelude::*;

const WORLD: &str = "orewyn:world";

/// The block that `/blink` changes.
const BLINKS: [i32; 3] = [2, 64, 2];

/// The repeater and where `/copy` puts its copy.
const REPEATERS: [[i32; 3]; 2] = [[2, 64, 12], [2, 64, 14]];
const REPEATER: &str = "minecraft:repeater[delay=4,facing=north,locked=false,powered=false]";

/// What `/look` names, in this order.
const LOOKED: [[i32; 3]; 6] = [
    // Dirt that breaks into its drops.
    [2, 63, 4],
    // Wheat that takes bone meal.
    [4, 64, 4],
    // An oak sapling.
    [8, 64, 8],
    // Planks that an explosion takes.
    [24, 63, 4],
    // Planks that an explosion without block damage leaves.
    [40, 63, 4],
    // A block that no tree grows from.
    [40, 63, 8],
];

/// The network NBT of the block entity of a stone that a piston moves east.
fn moving_stone() -> Vec<u8> {
    // A tag is its type, the length of its name, the name and the value.
    let mut nbt = vec![10];
    let mut tag = |kind: u8, name: &str, value: &[u8]| {
        let length = u8::try_from(name.len()).unwrap_or(0);
        nbt.extend([kind, 0, length]);
        nbt.extend(name.bytes());
        nbt.extend(value);
    };
    tag(8, "id", b"\x00\x10minecraft:piston");
    tag(
        10,
        "blockState",
        b"\x08\x00\x04Name\x00\x0fminecraft:stone\x00",
    );
    tag(3, "facing", &5_i32.to_be_bytes());
    tag(1, "extending", &[1]);
    tag(1, "source", &[0]);
    nbt.push(0);
    nbt
}

#[orewyn::plugin]
#[derive(Default)]
struct Causes {
    grown: u32,
    exploded: u32,
    spawned: Vec<String>,
    /// What each bone meal and tree was, by its ticket.
    asked: Vec<(Ticket, &'static str)>,
    answers: Vec<String>,
}

#[orewyn::handlers]
impl Causes {
    #[orewyn::command("setup")]
    fn setup(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let blocks = [
            ([2, 63, 4], "minecraft:dirt"),
            ([4, 63, 4], "minecraft:farmland"),
            ([4, 64, 4], "minecraft:wheat"),
            ([8, 63, 8], "minecraft:dirt"),
            ([8, 64, 8], "minecraft:oak_sapling"),
            ([24, 63, 4], "minecraft:oak_planks"),
            ([40, 63, 4], "minecraft:oak_planks"),
            ([40, 63, 8], "minecraft:glass"),
        ];
        let mut set = Vec::new();
        for (pos, name) in blocks {
            set.push((pos, ctx.block_state(name)?));
        }
        ctx.set_blocks(world, &set, false)
    }

    #[orewyn::command("cause")]
    fn cause(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        ctx.break_naturally(world, [2, 63, 4])?;
        let meal = ctx.bone_meal(world, [4, 64, 4])?;
        let oak = ctx.grow_tree(world, [8, 64, 8])?;
        let glass = ctx.grow_tree(world, [40, 63, 8])?;
        let planks = ctx.bone_meal(world, [40, 63, 4])?;
        self.asked = [
            (meal, "wheat"),
            (oak, "oak"),
            (glass, "glass"),
            (planks, "planks"),
        ]
        .into();
        let blast = Explosion {
            power: 3.0,
            fire: false,
            breaks_blocks: true,
        };
        ctx.explode(world, [24.5, 64.5, 4.5], blast)?;
        let harmless = Explosion {
            breaks_blocks: false,
            ..blast
        };
        ctx.explode(world, [40.5, 64.5, 4.5], harmless)?;
        ctx.strike_lightning(world, [12.5, 63.0, 12.5], true)?;
        ctx.after("shatter", 1)?;
        // Too strong, and one more than a tick takes.
        let strong = Explosion {
            power: 17.0,
            ..blast
        };
        let refused = ctx.explode(world, [0.5, 64.0, 0.5], strong);
        let text = refused.map_or_else(|e| e.message().to_owned(), |()| "caused".to_owned());
        ctx.tell(cmd.player()?, &text)
    }

    /// Writes the block entity of the moving block at the place of `/blink`. It tells the
    /// clients, which the core does not while it moves a block.
    #[orewyn::command("carry")]
    fn carry(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let moving = BlockEntity {
            at: BLINKS.into(),
            nbt: moving_stone(),
        };
        ctx.set_block_entities(world, &[moving])
    }

    /// Gold now, and diamond on the tick after it.
    #[orewyn::command("blink")]
    fn blink(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let gold = ctx.block_state("minecraft:gold_block")?;
        ctx.set_blocks(world, &[(BLINKS, gold)], false)?;
        ctx.after("blink", 1)
    }

    /// The second half of `/blink`, and an eye of ender that shatters outside any block hook.
    #[orewyn::timer]
    fn shatter(&mut self, ctx: &mut Ctx, name: &str) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        if name == "blink" {
            let diamond = ctx.block_state("minecraft:diamond_block")?;
            return ctx.set_blocks(world, &[(BLINKS, diamond)], false);
        }
        ctx.play_level_event(world, [2, 63, 4], 2003, 0)
    }

    #[orewyn::command("look")]
    fn look(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let player = cmd.player()?;
        for state in ctx.blocks(world, &LOOKED)? {
            let name = match state {
                Some(state) => ctx.block_state_name(state)?,
                None => "not loaded".to_owned(),
            };
            // How far bone meal takes wheat is a roll.
            let grown_wheat = name.starts_with("minecraft:wheat") && !name.ends_with("[age=0]");
            let name = if grown_wheat { "grown wheat" } else { &name };
            ctx.tell(player, name)?;
        }
        let grown = self.grown > 0;
        let exploded = self.exploded > 0;
        ctx.tell(player, &format!("grow {grown}, explode {exploded}"))?;
        ctx.tell(player, &self.answers.join(", "))?;
        let bolt = self.spawned.iter().any(|k| k.ends_with("lightning_bolt"));
        let item = self.spawned.iter().any(|k| k.ends_with("item"));
        ctx.tell(player, &format!("bolt {bolt}, item {item}"))
    }

    #[orewyn::command("repeat")]
    fn repeat(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let [[x, y, z], _] = REPEATERS;
        let blocks = [
            ([x, y - 1, z], ctx.block_state("minecraft:stone")?),
            ([x, y, z], ctx.block_state(REPEATER)?),
        ];
        ctx.set_blocks(world, &blocks, false)?;
        let tick = ScheduledTick {
            at: [x, y, z].into(),
            delay: 40,
            priority: 0,
            fluid: false,
        };
        ctx.schedule_ticks(world, vec![tick])
    }

    #[orewyn::command("copy")]
    fn copy(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let [from, [x, y, z]] = REPEATERS;
        let state = ctx
            .block(world, from)?
            .ok_or_else(|| Error::new("not loaded"))?;
        let stone = ctx.block_state("minecraft:stone")?;
        let mut ticks = ctx.scheduled_ticks(world, &[[0, 0]])?;
        ticks.retain(|t| <[i32; 3]>::from(t.at) == from);
        for tick in &mut ticks {
            tick.at = [x, y, z].into();
        }
        let blocks = vec![([x, y - 1, z], stone), ([x, y, z], state)];
        ctx.build(world, blocks, Vec::new(), false)?;
        ctx.schedule_ticks(world, ticks)
    }

    #[orewyn::command("repeaters")]
    fn repeaters(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let player = cmd.player()?;
        let ticks = ctx.scheduled_ticks(world, &[[0, 0]])?;
        let delays: Vec<u32> = REPEATERS
            .iter()
            .filter_map(|&at| ticks.iter().find(|t| <[i32; 3]>::from(t.at) == at))
            .map(|t| t.delay)
            .collect();
        let same = delays.windows(2).all(|d| d.first() == d.last());
        ctx.tell(
            player,
            &format!("{} ticks, same delay {same}", delays.len()),
        )?;
        for state in ctx.blocks(world, &REPEATERS)? {
            let state = state.ok_or_else(|| Error::new("not loaded"))?;
            let powered = ctx.block_state_name(state)?.contains("powered=true");
            ctx.tell(player, &format!("powered {powered}"))?;
        }
        Ok(())
    }

    #[orewyn::grew]
    fn grew(&mut self, _: &mut Ctx, reply: &Answer<bool>) {
        let asked = self.asked.iter().find(|(t, _)| *t == reply.ticket);
        if let (Some((_, what)), Ok(grew)) = (asked, &reply.result) {
            self.answers.push(format!("{what} {grew}"));
        }
    }

    #[orewyn::on("orewyn:block/grow")]
    fn grow(&mut self, _: &mut Ctx, _: &BlockGrow) -> Decisions<BlockGrow> {
        self.grown += 1;
        Decisions::new()
    }

    #[orewyn::on("orewyn:block/explode")]
    fn explode(&mut self, _: &mut Ctx, _: &BlockExplode) -> Decisions<BlockExplode> {
        self.exploded += 1;
        Decisions::new()
    }

    #[orewyn::on_world("orewyn:world/entity-spawned")]
    fn spawned(&mut self, _: &mut Ctx, event: &WorldEvent) {
        if let Some(entity) = &event.entity {
            self.spawned.push(entity.kind.clone());
        }
    }
}
