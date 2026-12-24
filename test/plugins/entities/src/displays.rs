//! The third player sees one entity of each kind that `describe` shapes.

use orewyn::entities::{Billboard, EntityData, ItemContext, TextAlignment};
use orewyn::prelude::*;

use super::said;

/// The entity of this number stands `number` blocks along x.
fn spawn(ctx: &mut Ctx, world: WorldHandle, number: u32, kind: &str, data: &EntityData) -> String {
    let at = [f64::from(number) + 0.5, 65.0, 4.5];
    let spawned = ctx.spawn_entity(world, number, kind, at, [0.0, 0.0]);
    said(spawned.and_then(|()| ctx.describe_entity(world, number, data)))
}

fn each(ctx: &mut Ctx, world: WorldHandle) -> [String; 4] {
    let block = ctx.block_state("minecraft:stone");
    let block = block.map(|state| EntityData::new().block(state).scale([2.0, 1.0, 0.5]));
    let item = EntityData::new()
        .item(Item::new("diamond"))
        .item_context(ItemContext::Ground)
        .brightness(15, 3);
    let text = EntityData::new()
        .text(&text!("Shop").color("gold"))
        .billboard(Billboard::Center)
        .text_shadow()
        .align(TextAlignment::Left)
        .glowing(true);
    let click = EntityData::new().size(2.0, 0.5).response(true);
    [
        block.map_or_else(
            |e| e.message().into(),
            |block| spawn(ctx, world, 11, "block_display", &block),
        ),
        spawn(ctx, world, 12, "item_display", &item),
        spawn(ctx, world, 13, "text_display", &text),
        spawn(ctx, world, 14, "interaction", &click),
    ]
}

/// The calls that the host refuses.
fn refused(ctx: &mut Ctx, world: WorldHandle) -> [String; 4] {
    let text = EntityData::new().text(&text!("no"));
    let unknown = EntityData::new().item(Item::new("dragon_egg_cup"));
    let flat = EntityData::new().size(-1.0, 1.0);
    [
        said(ctx.describe_entity(world, 11, &text)),
        said(ctx.describe_entity(world, 12, &unknown)),
        said(ctx.describe_entity(world, 14, &flat)),
        said(ctx.describe_entity(world, 99, &text)),
    ]
}

/// Spawns them.
pub(super) fn show(ctx: &mut Ctx, player: PlayerHandle, world: WorldHandle) {
    let spawned = each(ctx, world);
    let refused = refused(ctx, world);
    for line in spawned.into_iter().chain(refused) {
        let _ = ctx.tell(player, &line);
    }
}

/// Changes the text and removes the block, once clients saw them.
pub(super) fn change(ctx: &mut Ctx, player: PlayerHandle, world: WorldHandle) {
    let renamed = EntityData::new().text(&text!("Closed"));
    let _ = ctx.describe_entity(world, 13, &renamed);
    let _ = ctx.remove_entity(world, 11);
    let _ = ctx.tell(player, "displays done");
}
