//! `test:environment`: gives a player their own time, weather and border as the
//! player asks in chat, takes them back and moves the player to the arena. Says
//! what the host refused.

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:environment")]
#[derive(Default)]
pub(crate) struct Environment;

#[orewyn::handlers(id = "test:environment")]
impl Environment {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        let player = r.event.player;
        let done = match r.event.message.as_str() {
            "night" => ctx
                .player_time(player, 18_000, false)
                .and_then(|()| ctx.player_weather(player, Weather::Thunder))
                .and_then(|()| ctx.player_border(player, [8.0, 0.0, -8.0], 40.0, 10)),
            "noon" => ctx
                .player_time(player, 6000, true)
                .and_then(|()| ctx.player_weather(player, Weather::Rain))
                .and_then(|()| ctx.player_border(player, [0.0, 0.0, 0.0], 100.0, 3)),
            "reset" => ctx
                .reset_player_time(player)
                .and_then(|()| ctx.reset_player_weather(player))
                .and_then(|()| ctx.reset_player_border(player)),
            "arena" => ctx
                .world("orewyn:arena")
                .and_then(|w| ctx.move_player(player, w)),
            "wrong" => ctx.player_border(player, [0.0, 0.0, 0.0], 0.0, 0),
            _ => return,
        };
        if let Err(e) = done {
            let _ = ctx.tell(player, &format!("{e}"));
        }
    }
}
