//! `test:data` and `test:other`: values that plugins store on worlds, chunks, blocks, players,
//! entities and items.
#![no_std]
extern crate alloc;

use alloc::borrow::ToOwned;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use orewyn::chunks::BlockPos;
use orewyn::data::EntityName;
use orewyn::events::{HitTarget, PlayerChat, PlayerInteractEntity, Reaction, WorldEvent};
use orewyn::prelude::*;

const BLOCK: [i32; 3] = [0, 62, 0];
const CHEST: BlockPos = BlockPos { x: 2, y: 63, z: 0 };
/// The block that a piston pushes.
const PUSHED: [i32; 3] = [4, 63, 4];
const KEYS: [&str; 7] = ["bool", "int", "float", "text", "bytes", "list", "group"];

/// One value of each kind, in the order of [`KEYS`].
fn values() -> [DataValue; 7] {
    let group = BTreeMap::from([("inner".to_owned(), DataValue::from(2))]);
    [
        true.into(),
        (-5_000_000_000_i64).into(),
        1.25.into(),
        "Ann".into(),
        vec![0_u8, 200].into(),
        vec![DataValue::from(1), DataValue::from("two")].into(),
        group.into(),
    ]
}

/// Which of the values an owner holds unchanged.
fn kept(get: impl Fn(&str) -> Option<DataValue>) -> String {
    let found: Vec<&str> = KEYS
        .iter()
        .zip(values())
        .filter(|(k, v)| get(&format!("test:data/{k}")).as_ref() == Some(v))
        .map(|(k, _)| *k)
        .collect();
    found.join(" ")
}

fn said(result: Result<(), Error>) -> String {
    result.map_or_else(|e| String::from(e.message()), |()| String::from("ok"))
}

fn gem(value: i64) -> Item {
    Item::new("paper").with_data("test:data/int", value)
}

/// Four sheets of paper that hold one value of each kind.
fn full() -> Item {
    KEYS.iter()
        .zip(values())
        .fold(Item::new("paper").count(4), |item, (key, value)| {
            item.with_data(&format!("test:data/{key}"), value)
        })
}

/// `count [kinds kept]` of each stack, by slot.
fn holding(slots: &[(u8, Item)]) -> String {
    let each: Vec<String> = slots
        .iter()
        .map(|(_, item)| format!("{}x[{}]", item.amount(), kept(|k| item.data(k))))
        .collect();
    each.join(" ")
}

/// The words about the values that the tests of items and moved blocks ask for.
fn about_kept(
    ctx: &mut Ctx,
    world: WorldHandle,
    player: PlayerHandle,
    word: &str,
) -> Result<Option<String>, Error> {
    Ok(match word {
        "full" => {
            ctx.give_items(player, &[full()])?;
            None
        }
        "holds" => Some(holding(&ctx.inventory(player)?)),
        "stash" => {
            let chest = ctx.block_state("minecraft:chest")?;
            ctx.set_blocks(world, &[([CHEST.x, CHEST.y, CHEST.z], chest)], false)?;
            ctx.set_container(world, CHEST, &[(0, Some(full()))])?;
            None
        }
        "stashed" => Some(holding(&ctx.container(world, CHEST)?.slots)),
        // Another kind than the one stored, and a key that nothing is stored under.
        "mistype" => {
            let data = ctx.chunk_data(world, [0, 0])?;
            let number = data.get("test:data/text").and_then(|v| v.as_int());
            let text = data
                .get("test:data/int")
                .and_then(|v| v.as_text().map(ToOwned::to_owned));
            let absent = data.get("test:data/absent");
            Some(format!("{number:?} {text:?} {absent:?}"))
        }
        "cbig" => {
            let big = "x".repeat(40_000);
            Some(said(ctx.set_chunk_data(
                world,
                [0, 0],
                "test:data/big",
                big,
            )))
        }
        "gmark" => {
            ctx.set_block_data(world, PUSHED, "test:data/int", 1)?;
            None
        }
        "gread" => {
            let at = |x| ctx.block_data(world, [x, PUSHED[1], PUSHED[2]]);
            let values = [at(PUSHED[0])?, at(PUSHED[0] + 1)?]
                .map(|d| d.get("test:data/int").and_then(|v| v.as_int()));
            Some(format!("{values:?}"))
        }
        _ => None,
    })
}

/// The words about a player, each followed by its UUID.
fn about_player(ctx: &mut Ctx, word: &str, uuid: &str) -> Result<Option<String>, Error> {
    Ok(match word {
        "pset" => {
            for (key, value) in KEYS.iter().zip(values()) {
                ctx.set_player_data(uuid, &format!("test:data/{key}"), value)?;
            }
            ctx.share_player_data(uuid, "test:data/open", 1)?;
            None
        }
        "pread" => {
            let data = ctx.player_data(uuid)?;
            let open = data.get("test:data/open").and_then(|v| v.as_int());
            Some(format!("player [{}] open {open:?}", kept(|k| data.get(k))))
        }
        "pbig" => {
            let big = "x".repeat(40_000);
            Some(said(ctx.set_player_data(uuid, "test:data/big", big)))
        }
        _ => None,
    })
}

/// The words about the entity that this plugin spawns as its number 1.
fn about_entity(ctx: &mut Ctx, world: WorldHandle, word: &str) -> Result<Option<String>, Error> {
    Ok(match word {
        "espawn" => {
            ctx.spawn_entity(world, 1, "armor_stand", [0.5, 63.0, 0.5], [0.0, 0.0])?;
            for (key, value) in KEYS.iter().zip(values()) {
                ctx.set_entity_data(world, 1, &format!("test:data/{key}"), value)?;
            }
            ctx.share_entity_data(world, 1, "test:data/open", 1)?;
            None
        }
        "eread" => {
            let data = ctx.entity_data(world, 1)?;
            let open = data.get("test:data/open").and_then(|v| v.as_int());
            Some(format!("entity [{}] open {open:?}", kept(|k| data.get(k))))
        }
        // Another chunk.
        "emove" => {
            ctx.teleport_entity(world, 1, [24.5, 63.0, 0.5], [0.0, 0.0])?;
            None
        }
        "egone" => {
            ctx.remove_entity(world, 1)?;
            None
        }
        "enew" => {
            ctx.spawn_entity(world, 1, "armor_stand", [0.5, 63.0, 0.5], [0.0, 0.0])?;
            None
        }
        "ebig" => {
            let big = "x".repeat(40_000);
            Some(said(ctx.set_entity_data(world, 1, "test:data/big", big)))
        }
        _ => None,
    })
}

/// What the values of an entity named by its UUID are.
fn about_any(ctx: &Ctx, world: WorldHandle, uuid: u128) -> Result<String, Error> {
    let data = ctx.entity_data(world, EntityName::Uuid(uuid))?;
    let open = data.get("test:data/open").and_then(|v| v.as_int());
    Ok(format!("any [{}] open {open:?}", kept(|k| data.get(k))))
}

/// Writes every value on the entity that a player uses and no plugin spawned.
fn mark(ctx: &mut Ctx, used: &PlayerInteractEntity) -> Result<(), Error> {
    let HitTarget::Entity(entity) = &used.target else {
        return Ok(());
    };
    if !entity.plugin.is_empty() {
        return Ok(());
    }
    let world = ctx.world("orewyn:world")?;
    for (key, value) in KEYS.iter().zip(values()) {
        ctx.set_entity_data(
            world,
            EntityName::Uuid(entity.uuid),
            &format!("test:data/{key}"),
            value,
        )?;
    }
    ctx.share_entity_data(world, EntityName::Uuid(entity.uuid), "test:data/open", 1)?;
    ctx.tell(used.player, &format!("marked {:x}", entity.uuid))
}

fn run(ctx: &mut Ctx, player: PlayerHandle, word: &str) -> Result<Option<String>, Error> {
    let world = ctx.world("orewyn:world")?;
    if let Some((word, uuid)) = word.split_once(' ') {
        if word == "uread" {
            let uuid = u128::from_str_radix(uuid, 16).unwrap_or_default();
            return about_any(ctx, world, uuid).map(Some);
        }
        return about_player(ctx, word, uuid);
    }
    if word.starts_with('e') {
        return about_entity(ctx, world, word);
    }
    match word {
        "set" => {
            for (key, value) in KEYS.iter().zip(values()) {
                let key = format!("test:data/{key}");
                ctx.set_chunk_data(world, [0, 0], &key, value.clone())?;
                ctx.set_block_data(world, BLOCK, &key, value)?;
            }
            ctx.share_block_data(world, BLOCK, "test:data/open", 1)?;
        }
        "world" => {
            for (key, value) in KEYS.iter().zip(values()) {
                ctx.set_world_data(world, &format!("test:data/{key}"), value)?;
            }
            ctx.share_world_data(world, "test:data/open", 1)?;
        }
        "globe" => {
            let data = ctx.world_data(world)?;
            let open = data.get("test:data/open").and_then(|v| v.as_int());
            return Ok(Some(format!(
                "world [{}] open {open:?}",
                kept(|k| data.get(k))
            )));
        }
        "huge" => {
            let big = "x".repeat(40_000);
            return Ok(Some(said(ctx.set_world_data(world, "test:data/big", big))));
        }
        "read" => {
            let chunk = ctx.chunk_data(world, [0, 0])?;
            let block = ctx.block_data(world, BLOCK)?;
            let open = block.get("test:data/open").and_then(|v| v.as_int());
            return Ok(Some(format!(
                "chunk [{}] block [{}] open {open:?} shared {}",
                kept(|k| chunk.get(k)),
                kept(|k| block.get(k)),
                block.is_shared("test:data/open"),
            )));
        }
        "big" => {
            let big = "x".repeat(40_000);
            return Ok(Some(said(ctx.set_block_data(
                world,
                BLOCK,
                "test:data/big",
                big,
            ))));
        }
        "far" => {
            return Ok(Some(said(ctx.set_chunk_data(
                world,
                [900, 900],
                "test:data/int",
                1,
            ))));
        }
        "break" => {
            let gold = ctx.block_state("minecraft:gold_block")?;
            ctx.set_blocks(world, &[(BLOCK, gold)], false)?;
        }
        "items" => ctx.give_items(player, &[gem(1), gem(2), gem(1)])?,
        "store" => {
            let chest = ctx.block_state("minecraft:chest")?;
            ctx.set_blocks(world, &[([CHEST.x, CHEST.y, CHEST.z], chest)], false)?;
            ctx.set_container(world, CHEST, &[(0, Some(gem(7)))])?;
        }
        "pockets" => {
            let slots = ctx.inventory(player)?;
            return Ok(Some(listed(&slots)));
        }
        "chest" => {
            let chest = ctx.container(world, CHEST)?;
            return Ok(Some(listed(&chest.slots)));
        }
        _ => return about_kept(ctx, world, player, word),
    }
    Ok(None)
}

/// `count value` of each stack, by slot.
fn listed(slots: &[(u8, Item)]) -> String {
    let each: Vec<String> = slots
        .iter()
        .map(|(_, item)| {
            let value = item.data("test:data/int").and_then(|v| v.as_int());
            format!("{}x{value:?}", item.amount())
        })
        .collect();
    each.join(" ")
}

#[orewyn::plugin(id = "test:data")]
#[derive(Default)]
struct Keeper {
    /// Whether the next item that appears takes a value.
    tag: bool,
}

#[orewyn::handlers(id = "test:data")]
impl Keeper {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        let player = r.event.player;
        if r.event.message == "tag" {
            self.tag = true;
            return;
        }
        let told = match run(ctx, player, &r.event.message) {
            Ok(told) => told,
            Err(e) => Some(String::from(e.message())),
        };
        if let Some(told) = told {
            let _ = ctx.tell(player, &told);
        }
    }

    #[orewyn::react("orewyn:player/interact-entity")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerInteractEntity>) {
        if let Err(e) = mark(ctx, &r.event) {
            let _ = ctx.tell(r.event.player, e.message());
        }
    }

    #[orewyn::on_world("orewyn:world/entity-spawned")]
    fn spawned(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let Some(entity) = event.entity.as_ref().filter(|e| e.kind == "item") else {
            return;
        };
        if core::mem::take(&mut self.tag)
            && let Ok(world) = ctx.world("orewyn:world")
        {
            if let Err(e) =
                ctx.set_entity_data(world, EntityName::Uuid(entity.uuid), "test:data/int", 1)
            {
                ctx.warn(e.message());
            }
        }
    }
}

/// What another plugin may do with the values of an entity of `test:data`.
fn meddle_entity(ctx: &mut Ctx, player: PlayerHandle) {
    let told = match ctx.world("orewyn:world") {
        Ok(world) => {
            let it = ("test:data", 1);
            let own = said(ctx.set_entity_data(world, it, "test:data/int", 0));
            let drop = said(ctx.remove_entity_data(world, it, "test:data/open"));
            let open = said(ctx.set_entity_data(world, it, "test:data/open", 2));
            let seen = ctx
                .entity_data(world, it)
                .ok()
                .and_then(|d| d.get("test:data/text"));
            // Its own number 1 is another entity, and an entity of no plugin is none.
            let mine = said(ctx.entity_data(world, 1).map(|_| ()));
            let none = said(ctx.entity_data(world, ("", 1)).map(|_| ()));
            format!("{own} | {drop} | {open} | {seen:?} | {mine} | {none}")
        }
        Err(e) => String::from(e.message()),
    };
    let _ = ctx.tell(player, &told);
}

/// What another plugin may do with the values of the world.
fn meddle(ctx: &mut Ctx, player: PlayerHandle) {
    let told = match ctx.world("orewyn:world") {
        Ok(world) => {
            let own = said(ctx.set_world_data(world, "test:data/int", 0));
            let drop = said(ctx.remove_world_data(world, "test:data/open"));
            let open = said(ctx.set_world_data(world, "test:data/open", 2));
            format!("{own} | {drop} | {open}")
        }
        Err(e) => String::from(e.message()),
    };
    let _ = ctx.tell(player, &told);
}

#[orewyn::plugin(id = "test:other")]
#[derive(Default)]
struct Other;

#[orewyn::handlers(id = "test:other")]
impl Other {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        let player = r.event.player;
        if let Some(uuid) = r.event.message.strip_prefix("ptry ") {
            let own = said(ctx.set_player_data(uuid, "test:data/int", 0));
            let drop = said(ctx.remove_player_data(uuid, "test:data/open"));
            let open = said(ctx.set_player_data(uuid, "test:data/open", 2));
            let _ = ctx.tell(player, &format!("{own} | {drop} | {open}"));
            return;
        }
        if let Some(uuid) = r.event.message.strip_prefix("utry ") {
            let uuid = u128::from_str_radix(uuid, 16).unwrap_or_default();
            let told = match ctx.world("orewyn:world") {
                Ok(world) => {
                    let own = said(ctx.set_entity_data(
                        world,
                        EntityName::Uuid(uuid),
                        "test:data/int",
                        0,
                    ));
                    let open = said(ctx.set_entity_data(
                        world,
                        EntityName::Uuid(uuid),
                        "test:data/open",
                        2,
                    ));
                    format!("{own} | {open}")
                }
                Err(e) => String::from(e.message()),
            };
            let _ = ctx.tell(player, &told);
            return;
        }
        if r.event.message == "etry" {
            meddle_entity(ctx, player);
        }
        if r.event.message == "meddle" {
            meddle(ctx, r.event.player);
        }
        if r.event.message != "try" {
            return;
        }
        let told = match ctx.world("orewyn:world") {
            Ok(world) => {
                let own = said(ctx.set_block_data(world, BLOCK, "test:data/int", 0));
                let drop = said(ctx.remove_block_data(world, BLOCK, "test:data/open"));
                let open = said(ctx.set_block_data(world, BLOCK, "test:data/open", 2));
                let seen = ctx
                    .block_data(world, BLOCK)
                    .ok()
                    .and_then(|d| d.get("test:data/text"));
                format!("{own} | {drop} | {open} | {seen:?}")
            }
            Err(e) => String::from(e.message()),
        };
        let _ = ctx.tell(player, &told);
    }
}

orewyn::export!(Keeper, Other);
