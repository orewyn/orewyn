//! `/setup` puts the blocks, `/cause` causes one of everything that `host:blocks/write`
//! causes, and `/look` tells what became of the blocks and which events came.
#![no_std]

use orewyn::blocks::Explosion;
use orewyn::prelude::*;

const WORLD: &str = "orewyn:world";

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

#[orewyn::plugin]
#[derive(Default)]
struct Causes {
    grown: u32,
    exploded: u32,
    spawned: Vec<String>,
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
        ctx.bone_meal(world, [4, 64, 4])?;
        ctx.grow_tree(world, [8, 64, 8])?;
        ctx.grow_tree(world, [40, 63, 8])?;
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

    /// An eye of ender shatters outside any block hook.
    #[orewyn::timer]
    fn shatter(&mut self, ctx: &mut Ctx, _name: &str) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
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
        let bolt = self.spawned.iter().any(|k| k.ends_with("lightning_bolt"));
        let item = self.spawned.iter().any(|k| k.ends_with("item"));
        ctx.tell(player, &format!("bolt {bolt}, item {item}"))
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
