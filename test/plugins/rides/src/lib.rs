//! Test plugin for what players ride (issue #1568).
#![no_std]

extern crate alloc;

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::{String, ToString};

use orewyn::prelude::*;

/// Refuses a move of a vehicle past x = 6, and tells the player what it hears and reads.
#[orewyn::plugin(id = "test:rides")]
#[derive(Default)]
struct Rides;

fn read(ctx: &mut Ctx, player: PlayerHandle) -> String {
    match ctx.riding(player) {
        Ok(Some(r)) => format!("riding {} steering {}", r.kind, r.steering),
        Ok(None) => "riding nothing".to_owned(),
        Err(why) => why.to_string(),
    }
}

#[orewyn::handlers(id = "test:rides")]
impl Rides {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let text = read(ctx, event.player);
        let _ = ctx.tell(event.player, &text);
    }

    #[orewyn::react("orewyn:player/mount")]
    fn mounted(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMount>) {
        let v = &r.event.vehicle;
        let text = format!("mounted {} steering {}", v.kind, v.steering);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::on("orewyn:player/vehicle-move")]
    fn check(&mut self, _: &mut Ctx, ev: &PlayerVehicleMove) -> Decisions<PlayerVehicleMove> {
        if ev.to[0] > 6.0 {
            Decisions::new().cancel()
        } else {
            Decisions::new()
        }
    }

    #[orewyn::react("orewyn:player/vehicle-move")]
    fn moved(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerVehicleMove>) {
        let e = &r.event;
        let arrived = ctx.arrival().is_some();
        let text = format!(
            "{} from {:.1} to {:.1} yaw {:.0} ground {} timed {arrived}",
            read(ctx, e.player),
            e.vehicle.position[0],
            e.to[0],
            e.rotation[0],
            e.on_ground,
        );
        let _ = ctx.tell(e.player, &text);
    }

    #[orewyn::react("orewyn:player/dismount")]
    fn dismounted(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDismount>) {
        let text = format!("dismounted {:?}", r.event.reason);
        let _ = ctx.tell(r.event.player, &text);
    }
}

