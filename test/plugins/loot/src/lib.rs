//! `test:loot` changes loot tables in `orewyn:loot/load`. `test:loot-viewer` tells each player
//! who enters what a roll of those tables gives, and what an edit that is wrong says.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::events::{LootLoad, Reaction};
use orewyn::nbt_data::DataTarget;
use orewyn::prelude::*;

fn pool(item: &str) -> String {
    format!(r#"{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"{item}"}}]}}"#)
}

fn edit(ctx: &mut Ctx) -> Result<(), Error> {
    // A pool on a vanilla table, a new table, and a replaced vanilla table.
    ctx.add_loot_pool("minecraft:blocks/dirt", "gem", &pool("minecraft:diamond"))?;
    let gift = format!(r#"{{"pools":[{}]}}"#, pool("minecraft:stick"));
    ctx.set_loot_table("test:gift", &gift)?;
    let sand = ctx.vanilla_loot_table("minecraft:blocks/sand")?;
    let sand = sand.replace("minecraft:sand\"", "minecraft:glass\"");
    ctx.set_loot_table("minecraft:blocks/sand", &sand)
}

#[orewyn::plugin(id = "test:loot")]
#[derive(Default)]
struct Editor;

#[orewyn::handlers(id = "test:loot")]
impl Editor {
    #[orewyn::react("orewyn:loot/load")]
    fn load(&mut self, ctx: &mut Ctx, _event: &Reaction<'_, LootLoad>) {
        if let Err(e) = edit(ctx) {
            ctx.warn(e.message());
        }
    }
}

fn told(ctx: &mut Ctx, table: &str) -> String {
    match ctx.roll_loot(table, 1) {
        Ok(stacks) => {
            let stacks: Vec<_> = stacks
                .iter()
                .map(|s| format!("{} x{}", s.item, s.count))
                .collect();
            format!("{table}: {}", stacks.join(", "))
        }
        Err(e) => e.message().to_string(),
    }
}

/// Drops what coal ore gives to a pickaxe, what a cobweb gives to shears and what a burning
/// cow gives.
fn drop_rolled(ctx: &mut Ctx, world: WorldHandle, at: Vec3) -> Result<(), Error> {
    let (pickaxe, shears) = (Item::new("iron_pickaxe"), Item::new("shears"));
    let broken = |block, tool| LootContext {
        block: Some(block),
        tool: Some(tool),
        by_player: true,
        ..LootContext::default()
    };
    let cow = LootContext {
        mob: Some(LootMob {
            kind: "minecraft:cow",
            on_fire: true,
            ..LootMob::default()
        }),
        ..LootContext::default()
    };
    let coal = broken(ctx.block_state("minecraft:coal_ore")?, &pickaxe);
    let web = broken(ctx.block_state("minecraft:cobweb")?, &shears);
    let rolls = [
        ("minecraft:blocks/coal_ore", coal),
        ("minecraft:blocks/cobweb", web),
        ("minecraft:entities/cow", cow),
    ];
    for (table, context) in rolls {
        for stack in ctx.roll_loot_with(world, table, &context)? {
            ctx.spawn_item(world, at, [0.0; 3], &stack, 32_000)?;
        }
    }
    Ok(())
}

/// The numbers of vanilla's, a data pack's and a written provider for the default context, a
/// blast furnace and a pig.
fn computed(ctx: &mut Ctx, world: WorldHandle) -> Result<String, Error> {
    let furnace = LootContext {
        block: Some(ctx.block_state("minecraft:blast_furnace")?),
        ..LootContext::default()
    };
    let pig = LootContext {
        mob: Some(LootMob {
            kind: "minecraft:pig",
            ..LootMob::default()
        }),
        ..LootContext::default()
    };
    // Written as SNBT: 1 for a pig and 0 for all else.
    let written = "{type:'minecraft:conditional',condition:{type:'minecraft:entity_properties',\
                   entity:'target_entity',predicate:{'minecraft:entity_type':'minecraft:pig'}},\
                   on_true:1}";
    let mut lines = Vec::new();
    for context in [LootContext::default(), furnace, pig] {
        let coal = ctx.compute_int(world, "minecraft:cooking/time_coal", &context, None)?;
        let speed = ctx.compute_float(world, "minecraft:cooking/speed_default", &context, None)?;
        let pack = ctx.compute_int(world, "t:seven", &context, None)?;
        let pigs = ctx.compute_int(world, written, &context, None)?;
        lines.push(format!("{coal} {speed} {pack} {pigs}"));
    }
    let zero = r#"{"type":"div","left":1,"right":0}"#;
    if let Err(e) = ctx.compute_int(world, zero, &LootContext::default(), None) {
        lines.push(e.message().to_string());
    }
    Ok(lines.join(", "))
}

/// What a command storage holds and what the attributes of the world are, at the player and
/// with no place.
fn read(ctx: &mut Ctx, world: WorldHandle, at: Vec3) -> Result<String, Error> {
    let stored = r#"{"type":"storage","storage":"test:loot","path":"kept.n","fallback":-1}"#;
    let attribute = |name: &str| {
        format!(r#"{{"type":"environment_attribute","attribute":"minecraft:{name}"}}"#)
    };
    let here = LootContext {
        at: Some(at),
        ..LootContext::default()
    };
    let nowhere = LootContext::default();
    let n = ctx.compute_int(world, stored, &nowhere, None)?;
    let light = ctx.compute_float(
        world,
        &attribute("gameplay/sky_light_level"),
        &nowhere,
        None,
    )?;
    let fog = attribute("visual/water_fog_end_distance");
    let there = ctx.compute_float(world, &fog, &here, None)?;
    let without = ctx.compute_float(world, &fog, &nowhere, None)?;
    Ok(format!("read {n} {light} {there} {without}"))
}

#[orewyn::plugin(id = "test:loot-viewer")]
#[derive(Default)]
struct Viewer;

#[orewyn::handlers(id = "test:loot-viewer")]
impl Viewer {
    #[orewyn::command("droploot", needs_player)]
    fn drop_loot(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<Text, Error> {
        let world = ctx.world_of(cmd.player()?)?;
        drop_rolled(ctx, world, cmd.position())?;
        Ok(text!("dropped"))
    }

    #[orewyn::command("computed", needs_player)]
    fn compute(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<Text, Error> {
        let world = ctx.world_of(cmd.player()?)?;
        Ok(text!("{}", computed(ctx, world)?))
    }

    #[orewyn::command("keep", needs_player)]
    fn keep(&mut self, ctx: &mut Ctx, _: &Command) -> Result<Text, Error> {
        ctx.merge_data(DataTarget::Storage("test:loot"), "", "{kept:{n:41.9d}}")?;
        Ok(text!("kept"))
    }

    #[orewyn::command("read", needs_player)]
    fn read(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<Text, Error> {
        let world = ctx.world_of(cmd.player()?)?;
        Ok(text!("{}", read(ctx, world, cmd.position())?))
    }

    #[orewyn::command("dropped", needs_player)]
    fn dropped(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<Text, Error> {
        let world = ctx.world_of(cmd.player()?)?;
        let loose = ctx.loose_items(world, cmd.position(), 8.0)?;
        let mut items: Vec<_> = loose.iter().map(|l| l.item.id().to_string()).collect();
        items.sort();
        Ok(text!("loose: {}", items.join(" ")))
    }

    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let tables = [
            "minecraft:blocks/dirt",
            "test:gift",
            "minecraft:blocks/sand",
        ];
        let mut lines: Vec<_> = tables.iter().map(|t| told(ctx, t)).collect();
        let bad = pool("minecraft:no_such_item");
        if let Err(e) = ctx.add_loot_pool("minecraft:blocks/dirt", "bad", &bad) {
            lines.push(e.message().to_string());
        }
        for line in lines {
            // A player that left again has a stale handle: nobody is there to tell.
            let _ = ctx.tell(event.player, &line);
        }
    }
}

orewyn::export!(Editor, Viewer);
