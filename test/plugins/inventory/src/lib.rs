//! `test:kit` reads and changes inventories and containers when a player says a word.
//! `test:editor` reads them on every click and tick and writes back what it read.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::chunks::BlockPos;
use orewyn::events::{PlayerChat, PlayerContainerClick, Reaction};
use orewyn::prelude::*;

/// The blocks without a screen that the tests place in a row, each with the slot, the item and
/// the count that `stock` writes.
const HOLDERS: [(i32, u8, &str, u8); 6] = [
    (-2, 0, "pumpkin_pie", 1),
    (-1, 0, "beef", 1),
    (1, 0, "music_disc_cat", 1),
    (2, 0, "stone", 3),
    (3, 2, "book", 1),
    (4, 1, "diamond", 3),
];

const fn holder(z: i32) -> BlockPos {
    BlockPos { x: 2, y: 63, z }
}

/// The chest that the tests place.
const CHEST: BlockPos = BlockPos { x: 2, y: 63, z: 0 };

fn listed(slots: &[(u8, Item)]) -> String {
    let each: Vec<String> = slots
        .iter()
        .map(|(slot, item)| {
            let name = item.name_text().unwrap_or_default();
            format!("{slot} {} {} {name}", item.id(), item.amount())
        })
        .collect();
    each.join("; ")
}

fn kit(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.clear_inventory(player)?;
    ctx.set_slot(
        player,
        slot::HEAD,
        Some(&Item::new("iron_helmet").damage(3)),
    )?;
    let bread = Item::new("bread")
        .count(16)
        .name(text!("Lunch").color("gold"))
        .lore(Text::plain("Fresh"));
    let head = Item::new("player_head").head_of("Ann");
    ctx.give_items(player, &[bread, head])?;
    ctx.select_slot(player, 2)
}

/// Writes, reads or empties the blocks without a screen.
fn holders(ctx: &mut Ctx, word: &str) -> Result<Option<String>, Error> {
    let world = ctx.world("orewyn:world")?;
    let mut told = Vec::new();
    for (z, slot, item, count) in HOLDERS {
        match word {
            "stock" => {
                let item = Item::new(item).count(count);
                ctx.set_container(world, holder(z), &[(slot, Some(item))])?;
            }
            "unstock" => ctx.clear_container(world, holder(z))?,
            _ => {
                let held = ctx.container(world, holder(z))?;
                told.push(format!("{}: {}", held.size, listed(&held.slots)));
            }
        }
    }
    Ok((!told.is_empty()).then(|| told.join(" | ")))
}

/// What the blocks without a screen refuse to hold.
fn cram(ctx: &mut Ctx) -> Result<Option<String>, Error> {
    let world = ctx.world("orewyn:world")?;
    let books = Item::new("book").count(2);
    let writes = [(holder(3), books), (holder(-2), Item::new("stone"))];
    let told: Vec<String> = writes
        .into_iter()
        .map(
            |(at, item)| match ctx.set_container(world, at, &[(0, Some(item))]) {
                Ok(()) => String::new(),
                Err(e) => String::from(e.message()),
            },
        )
        .collect();
    Ok(Some(told.join("; ")))
}

/// Where `rush` places its campfire.
const RUSH: BlockPos = BlockPos { x: 2, y: 63, z: -3 };

/// Places a campfire and writes a stack into it in the same tick, before it can be read.
fn rush(ctx: &mut Ctx) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    let fire = ctx.block_state("minecraft:campfire")?;
    ctx.set_blocks(world, &[([RUSH.x, RUSH.y, RUSH.z], fire)], false)?;
    ctx.set_container(world, RUSH, &[(0, Some(Item::new("beef").count(5)))])
}

fn run(ctx: &mut Ctx, player: PlayerHandle, word: &str) -> Result<Option<String>, Error> {
    let world = ctx.world("orewyn:world")?;
    match word {
        "kit" => kit(ctx, player)?,
        "read" => {
            let held = ctx.held_slot(player)?;
            let slots = ctx.inventory(player)?;
            return Ok(Some(format!("held {held}: {}", listed(&slots))));
        }
        "take" => ctx.take_items(player, "bread", 10)?,
        "strip" => ctx.clear_inventory(player)?,
        "fill" => {
            let gem = Item::new("diamond").count(5).name(Text::plain("Gem"));
            let last = Item::new("stone").count(64);
            ctx.set_container(world, CHEST, &[(0, Some(gem)), (26, Some(last))])?;
        }
        "look" => {
            let chest = ctx.container(world, CHEST)?;
            return Ok(Some(format!("{}: {}", chest.size, listed(&chest.slots))));
        }
        "empty" => ctx.clear_container(world, CHEST)?,
        "stock" | "unstock" | "peek" => return holders(ctx, word),
        "cram" => return cram(ctx),
        "rush" => rush(ctx)?,
        "rushed" => {
            let held = ctx.container(ctx.world("orewyn:world")?, RUSH)?;
            return Ok(Some(listed(&held.slots)));
        }
        "wrong" => {
            let bread = Item::new("bread").count(65);
            let too_many = ctx.set_slot(player, slot::hotbar(0), Some(&bread));
            let unknown = ctx.give_items(player, &[Item::new("no_such_item")]);
            let messages = [too_many, unknown].map(|r| match r {
                Ok(()) => String::new(),
                Err(e) => String::from(e.message()),
            });
            return Ok(Some(messages.join("; ")));
        }
        _ => {}
    }
    Ok(None)
}

#[orewyn::plugin(id = "test:kit")]
#[derive(Default)]
struct Kit;

#[orewyn::handlers(id = "test:kit")]
impl Kit {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        let player = r.event.player;
        let told = match run(ctx, player, &r.event.message) {
            Ok(told) => told,
            Err(e) => Some(String::from(e.message())),
        };
        if let Some(told) = told {
            let _ = ctx.tell(player, &told);
        }
    }
}

/// Writes back every slot of the player and of the chest as it reads them now.
fn write_back(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let carried = ctx.inventory(player)?;
    for n in slot::HEAD..=slot::OFF_HAND {
        let item = carried.iter().find(|s| s.0 == n).map(|s| &s.1);
        ctx.set_slot(player, n, item)?;
    }
    let world = ctx.world("orewyn:world")?;
    let chest = ctx.container(world, CHEST)?;
    let slots: Vec<(u8, Option<Item>)> = (0..chest.size)
        .map(|n| {
            (
                n,
                chest.slots.iter().find(|s| s.0 == n).map(|s| s.1.clone()),
            )
        })
        .collect();
    ctx.set_container(world, CHEST, &slots)?;
    // Moves stacks about under the player's hands, and leaves nothing behind.
    ctx.give_items(player, &[Item::new("cobblestone")])?;
    ctx.take_items(player, "cobblestone", 1)
}

#[orewyn::plugin(id = "test:editor")]
#[derive(Default)]
struct Editor {
    players: Vec<PlayerHandle>,
}

#[orewyn::handlers(id = "test:editor")]
impl Editor {
    #[orewyn::react("orewyn:player/container-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerContainerClick>) {
        let player = r.event.player;
        if !self.players.contains(&player) {
            self.players.push(player);
        }
        if let Err(e) = write_back(ctx, player) {
            ctx.warn(&format!("edit failed: {}", e.message()));
        }
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        // A player who left has a stale handle.
        self.players.retain(|p| write_back(ctx, *p).is_ok());
    }
}

orewyn::export!(Kit, Editor);
