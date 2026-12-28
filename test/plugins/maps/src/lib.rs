//! `test:maps` hears the use of an empty map and gives the player a new map of where they
//! stand.
#![no_std]
extern crate alloc;

use alloc::format;

use orewyn::events::{PlayerUseItem, Reaction};
use orewyn::nbt_data::Tag;
use orewyn::prelude::*;

/// The `x` and `z` of the block that a player stands in.
fn stands(ctx: &mut Ctx, player: PlayerHandle) -> Option<(i32, i32)> {
    let players = ctx.query("players")?;
    let rows = players.column::<[u8; 40]>("host:player/position");
    let (_, row) = players
        .players()
        .zip(rows.iter())
        .find(|(who, _)| *who == player)?;
    let block = |at: usize| {
        let bytes = row.get(at..at + 8).and_then(|b| b.try_into().ok());
        let exact = f64::from_le_bytes(bytes.unwrap_or_default());
        // The cast saturates, and rounds down only what is not negative.
        #[allow(clippy::cast_possible_truncation, reason = "a block coordinate")]
        let whole = exact as i32;
        whole - i32::from(f64::from(whole) > exact)
    };
    Some((block(8), block(24)))
}

/// Takes one empty map and gives the new one.
fn fill(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let Some((x, z)) = stands(ctx, player) else {
        return Ok(());
    };
    let world = ctx.world_of(player)?;
    let id = ctx.create_map(world, x, z, 0)?;
    let map = Item::new("filled_map").component("minecraft:map_id", Tag::Int(id));
    ctx.take_items(player, "map", 1)?;
    ctx.give_items(player, &[map])
}

#[orewyn::plugin(id = "test:maps")]
#[derive(Default)]
struct Maps;

#[orewyn::handlers(id = "test:maps")]
impl Maps {
    #[orewyn::react("orewyn:player/use-item")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseItem>) {
        if r.event.item.as_deref() != Some("minecraft:map") {
            return;
        }
        if let Err(e) = fill(ctx, r.event.player) {
            let _ = ctx.tell(r.event.player, &format!("no map: {}", e.message()));
        }
    }
}
