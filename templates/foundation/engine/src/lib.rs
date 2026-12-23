//! A foundation and an extension in one plugin. It provides the two test engine
//! contracts (speed and collision) and sets the MOTD of the server list.
//! It keeps no state.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::prelude::*;
// A contract function takes the handle of the WIT. The SDK's `PlayerHandle` has `to_wit()` for callers.
use orewyn::world::host::types::handles::PlayerHandle as Who;

/// Blocks per second before any boost.
const BASE_SPEED: u32 = 4;

#[orewyn::plugin]
struct Engine;

#[orewyn::handlers]
impl Engine {
    /// The extension part: game logic on an event.
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        Decisions::new().set_motd(Text::plain(format!("Engine on, base speed {BASE_SPEED}")))
    }
}

/// The foundation part, first contract. The signatures are the WIT's.
#[orewyn::provides("test:engine-motion/api@1.0")]
impl Engine {
    fn speed_of(&mut self, _who: Who) -> Result<u32, String> {
        Ok(BASE_SPEED)
    }

    fn boost(&mut self, _who: Who, amount: u32) -> Result<u32, String> {
        Ok(BASE_SPEED.saturating_add(amount))
    }
}

/// The foundation part, second contract.
#[orewyn::provides("test:engine-collision/api@1.0")]
impl Engine {
    fn can_stand(&mut self, _who: Who, _x: i32, y: i32, _z: i32) -> Result<bool, String> {
        Ok(y >= 0)
    }
}
