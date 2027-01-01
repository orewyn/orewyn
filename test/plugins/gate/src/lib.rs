//! A permission plugin that traps on `Trap`, and on `Late` while no `Key` is online, and never
//! answers about `Mute`. It denies `/kit give` to Ann and allows `/warp` to Bob.
#![no_std]

use orewyn::permissions::Permissions;
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Gate;

#[orewyn::handlers]
impl Gate {
    #[orewyn::on_world("orewyn:world/permissions-wanted")]
    fn wanted(&mut self, ctx: &mut Ctx, event: &WorldEvent) -> Result<(), Error> {
        let name = ctx.player_name(event.player)?;
        let mut permissions = Permissions::new();
        match name.as_str() {
            "Mute" => return Ok(()),
            "Trap" => panic!("the permissions of Trap cannot be read"),
            "Late" => {
                let mut open = false;
                for player in ctx.online_players()? {
                    open |= ctx.player_name(player)? == "Key";
                }
                assert!(open, "the permissions of Late cannot be read yet");
            }
            "Ann" => {
                permissions.deny("test:command.kit.give");
            }
            "Bob" => {
                permissions.allow("test:warp");
            }
            _ => {}
        }
        ctx.set_permissions(event.player, &permissions)
    }
}
