//! `test:maps` hears the use of an empty map and gives the player a new map of where they
//! stand. Its commands draw on maps and put a cursor on them.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;

use orewyn::events::{PlayerUseItem, Reaction};
use orewyn::maps::{Cursor, MapCanvas};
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

/// The colour of one byte of a command.
fn byte(color: i32) -> u8 {
    u8::try_from(color).unwrap_or_default()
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

    /// A square of 4 by 4 pixels, for everyone.
    #[orewyn::command("paint <map:int> <color:int>")]
    fn paint(&mut self, ctx: &mut Ctx, _: &Command, map: i32, color: i32) -> Result<(), Error> {
        ctx.set_map_pixels_for_all(map, 10, 20, 4, &[byte(color); 16])
    }

    /// The same square, for one player.
    #[orewyn::command("tint <who:player> <map:int> <color:int>")]
    fn tint(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: PlayerHandle,
        map: i32,
        color: i32,
    ) -> Result<(), Error> {
        ctx.set_map_pixels(who, map, 10, 20, 4, &[byte(color); 16])
    }

    /// A named cross in the middle of a map that stops marking players.
    #[orewyn::command("flag <map:int>")]
    fn flag(&mut self, ctx: &mut Ctx, _: &Command, map: i32) -> Result<(), Error> {
        ctx.set_map_tracking(map, false)?;
        let cross = Cursor {
            kind: "minecraft:red_x".into(),
            x: 0,
            z: 0,
            rotation: 8,
            name: Some("Here".into()),
        };
        ctx.set_map_cursors_for_all(map, &[cross])
    }

    /// A line of colour across two maps side by side.
    #[orewyn::command("picture <left:int> <right:int>")]
    fn picture(&mut self, ctx: &mut Ctx, _: &Command, left: i32, right: i32) -> Result<(), Error> {
        let mut canvas = MapCanvas::new(2, 1)?;
        canvas.fill(120, 0, 16, 1, 18);
        ctx.set_map_canvas_for_all(&[left, right], &canvas)
    }

    /// What the host says about a map.
    #[orewyn::command("about <map:int>")]
    fn about(&mut self, ctx: &mut Ctx, _: &Command, map: i32) -> Result<String, Error> {
        let info = ctx.map_info(map)?;
        Ok(info.map_or_else(
            || "no map".into(),
            |i| format!("{} {} {} {} {}", i.world, i.x, i.z, i.scale, i.locked),
        ))
    }
}
