//! What the test makes of the things that the core runs, and what it does with them.

use alloc::format;

use orewyn::chunks::BlockPos;
use orewyn::nbt_data::{Compound, Tag};
use orewyn::prelude::*;

/// Where the loose diamonds lie, and the chest that they are moved into.
const ITEMS: [f64; 3] = [3.5, 63.0, 3.5];
const CHEST: [i32; 3] = [5, 63, 3];
/// Where the minecart starts, on a rail that runs south.
const CART: [f64; 3] = [-2.5, 63.0, 0.5];
/// Where the summoned zombie stands.
const GUARD: [f64; 3] = [2.5, 63.0, 0.5];
/// Where the minecart with a name stands.
const NAMED: [f64; 3] = [0.5, 63.0, 2.5];

/// Drops experience at the feet of the player, after a call that the host refuses.
pub(crate) fn orbs(ctx: &mut Ctx, player: PlayerHandle, at: Vec3) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    let refused = ctx.spawn_experience(world, at, 40_000).is_err();
    ctx.spawn_experience(world, at, 10)?;
    ctx.tell(player, &format!("dropped, refused {refused}"))
}

/// The same drop, arrow and bolt in the lobby and in the arena, all in one tick.
pub(crate) fn twice(ctx: &mut Ctx) -> Result<(), Error> {
    for (name, height) in [("orewyn:lobby", 64.0), ("orewyn:arena", 100.0)] {
        let world = ctx.world(name)?;
        let at = [2.5, height, 2.5];
        ctx.spawn_item(world, at, [0.0; 3], &Item::new("stick"), 32_767)?;
        ctx.spawn_projectile(world, at, [0.0; 3], &Item::new("snowball"), None)?;
        ctx.strike_lightning(world, at, true)?;
    }
    Ok(())
}

/// A rail and a chest.
pub(crate) fn build(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    let rail = ctx.block_state("minecraft:rail")?;
    let chest = ctx.block_state("minecraft:chest")?;
    let mut blocks = alloc::vec![(CHEST, chest)];
    blocks.extend((-2..10).map(|z| ([-3, 63, z], rail)));
    ctx.set_blocks(world, &blocks, false)?;
    ctx.tell(player, "built")
}

/// One of each, and the calls that the host refuses.
pub(crate) fn spawn(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    let diamonds = Item::new("diamond").count(3);
    ctx.spawn_item(world, ITEMS, [0.0; 3], &diamonds, 200)?;
    ctx.spawn_tnt(world, [12, 63, 12], 40, Some(player))?;
    let arrow = Item::new("arrow");
    ctx.spawn_projectile(
        world,
        [0.5, 68.0, 4.5],
        [0.0, 0.0, 0.3],
        &arrow,
        Some(player),
    )?;
    let sand = ctx.block_state("minecraft:sand")?;
    ctx.spawn_falling_block(world, [2, 70, 6], sand.0)?;
    ctx.spawn_minecart(world, "minecart", CART)?;
    let stick = Item::new("stick");
    let refused = [
        ctx.spawn_projectile(world, ITEMS, [0.0; 3], &stick, None)
            .is_err(),
        ctx.spawn_minecart(world, "oak_boat", CART).is_err(),
        ctx.spawn_item(world, ITEMS, [10.0, 0.0, 0.0], &stick, 0)
            .is_err(),
    ];
    ctx.tell(player, &format!("spawned, refused {refused:?}"))
}

/// What lies near the items and what rides near the rail.
pub(crate) fn found(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    for loose in ctx.loose_items(world, ITEMS, 1.0)? {
        let line = format!("item {} {}", loose.item.id(), loose.item.amount());
        ctx.tell(player, &line)?;
    }
    for cart in ctx.minecarts(world, CART, 32.0)? {
        let line = format!(
            "cart {} moved={}",
            cart.kind,
            cart.position.z > CART[2] + 0.5
        );
        ctx.tell(player, &line)?;
    }
    let held = ctx.container(world, BlockPos::new(CHEST[0], CHEST[1], CHEST[2]))?;
    for (_, item) in &held.slots {
        let line = format!("chest {} {}", item.id(), item.amount());
        ctx.tell(player, &line)?;
    }
    let sand = ctx.block(world, [2, 63, 6])?;
    let fell = sand == Some(ctx.block_state("minecraft:sand")?);
    ctx.tell(player, &format!("done, fell={fell}"))
}

/// Takes one diamond, moves the rest into the chest and pushes the cart.
pub(crate) fn act(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    for loose in ctx.loose_items(world, ITEMS, 1.0)? {
        ctx.take_item(world, &loose, 1)?;
        ctx.move_item_into(world, &loose, CHEST)?;
    }
    for cart in ctx.minecarts(world, CART, 32.0)? {
        ctx.push_cart(world, &cart, [0.0, 0.0, 0.4])?;
    }
    ctx.tell(player, "acted")
}

/// A zombie with a name and gear, as `/summon` would make it, and the calls that the host
/// refuses.
pub(crate) fn guard(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    let worn = |item: &str| {
        let id = Tag::String(item.into());
        Tag::Compound(Compound::from([("id".into(), id)]))
    };
    let equipment = Compound::from([
        ("head".into(), worn("minecraft:iron_helmet")),
        ("mainhand".into(), worn("minecraft:iron_sword")),
    ]);
    let data = Compound::from([
        ("CustomName".into(), Tag::String("Guard".into())),
        ("equipment".into(), Tag::Compound(equipment)),
    ]);
    let huge = Compound::from([("a".into(), Tag::ByteArray(alloc::vec![0; 70_000]))]);
    let refused = [
        ctx.summon(world, "item", GUARD, 0.0, None).is_err(),
        ctx.summon(world, "zombie", GUARD, 0.0, Some(&huge))
            .is_err(),
    ];
    ctx.summon(world, "zombie", GUARD, 90.0, Some(&data))?;
    ctx.tell(player, &format!("summoned, refused {refused:?}"))
}

/// A chest minecart from an item with a name and entity data, and an item that is no
/// minecart, which the host refuses.
pub(crate) fn named(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    let data = Compound::from([
        ("id".into(), Tag::String("minecraft:chest_minecart".into())),
        ("CustomNameVisible".into(), Tag::Byte(1)),
    ]);
    let cart = Item::new("chest_minecart")
        .component("minecraft:custom_name", Tag::String("Post".into()))
        .component("minecraft:entity_data", Tag::Compound(data));
    let refused = ctx
        .spawn_minecart_from(world, &Item::new("stick"), NAMED)
        .is_err();
    ctx.spawn_minecart_from(world, &cart, NAMED)?;
    ctx.tell(player, &format!("laid, refused {refused}"))
}
