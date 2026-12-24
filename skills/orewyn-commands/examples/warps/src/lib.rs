//! `/warp <place>` for everyone, and `/warp send` for those who hold
//! `acme:warp-admin`.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::prelude::*;

#[orewyn::plugin]
struct Warps;

#[orewyn::handlers]
impl Warps {
    /// Goes to a place.
    #[orewyn::command("warp <place:spawn|arena>", needs_player)]
    fn warp(&mut self, ctx: &mut Ctx, cmd: &Command, place: &str) -> Result<Text, Error> {
        let x = if place == "spawn" { 0.5 } else { 40.5 };
        ctx.teleport(cmd.player()?, [x, 100.0, 0.5], [0.0, 0.0])?;
        Ok(text!("Welcome to {place}"))
    }

    #[orewyn::command("back [spot:position]")]
    fn back(&mut self, _ctx: &mut Ctx, _cmd: &Command, spot: Option<[f64; 3]>) -> Text {
        text!("Back to {}", if spot.is_some() { "there" } else { "spawn" })
    }

    #[orewyn::command("home <name:word>")]
    fn home(&mut self, _ctx: &mut Ctx, _cmd: &Command, name: &str) -> Text {
        text!("Home {name}")
    }

    /// The words that the client offers for `<name:word>`.
    #[orewyn::suggests("home <name:word>", "name")]
    fn homes(&mut self, _ctx: &mut Ctx, _at: &PlayerCommandSuggest) -> Vec<String> {
        // A real plugin lists the homes of `at.player`.
        Vec::from([String::from("base")])
    }

    #[orewyn::command(
        "warp send <who:players> <to:position>",
        permission = "acme:warp-admin"
    )]
    fn send(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        to: [f64; 3],
    ) -> Result<Text, Error> {
        for player in who {
            ctx.teleport(*player, to, [0.0, 0.0])?;
        }
        Ok(text!("Sent {} players", who.len()))
    }
}
