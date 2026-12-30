//! The test plugins of the roles: `test:route` runs on a proxy and picks the
//! game instance of each new player by their name, `test:route-game` runs on a
//! game instance only and would refuse every login of a proxy that ran it.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:route")]
struct Route;

#[orewyn::handlers(id = "test:route")]
impl Route {
    #[orewyn::on("orewyn:player/login")]
    fn login(&mut self, _: &mut Ctx, ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        match ev.name.as_str() {
            "Bo" => Decisions::new().set_instance("game-2"),
            "Lost" => Decisions::new().set_instance("game-9"),
            // External instances.
            "Lou" | "Lea" => Decisions::new().set_instance("lobby"),
            "Gone" => Decisions::new().set_instance("gone"),
            "Locked" => Decisions::new().set_instance("online"),
            "Barred" => Decisions::new().cancel().set_reason("barred by the proxy"),
            // `to_<name>` goes to the instance of that name.
            name => match name.strip_prefix("to_") {
                Some(instance) => Decisions::new().set_instance(instance),
                None => Decisions::new(),
            },
        }
    }

    /// A move to `game-2` or `game-4` keeps the client in play, and one from
    /// `game-1` to `game-4` goes on whatever differs. One to `game-3` traps.
    #[orewyn::on("orewyn:player/switch")]
    fn switch(&mut self, _: &mut Ctx, ev: &PlayerSwitch) -> Decisions<PlayerSwitch> {
        assert!(ev.to != "game-3", "a plugin that fails");
        match ev.to.as_str() {
            "game-4" if ev.from == "game-1" => Decisions::new().skip_loading_screen_unchecked(),
            "game-2" | "game-4" => Decisions::new().skip_loading_screen(),
            _ => Decisions::new(),
        }
    }
}

#[orewyn::plugin(id = "test:route-game")]
struct GameOnly;

#[orewyn::handlers(id = "test:route-game")]
impl GameOnly {
    #[orewyn::on("orewyn:player/login")]
    fn login(&mut self, _: &mut Ctx, ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        if ev.name == "Ungamed" {
            return Decisions::new()
                .cancel()
                .set_reason("barred by the game plugin");
        }
        if ev.name == "Strayed" {
            return Decisions::new().set_instance("game-2");
        }
        Decisions::new()
    }
}

orewyn::export!(Route, GameOnly);
