//! The test plugin of plugin commands (milestone 0.2.4).

use loam::prelude::*;

/// Answers `warp` and `hello`.
#[loam::plugin(id = "test:commands")]
pub(crate) struct Commands;

#[loam::handlers(id = "test:commands")]
impl Commands {
    #[loam::react("loam:player/command")]
    fn ran(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerCommand>) {
        let command = &r.event;
        let answer = match command.name() {
            "warp" => command
                .args()
                .fold(String::from("warp"), |line, arg| line + " " + arg),
            "hello" => format!(
                "hello {}",
                ctx.has_permission(command.player, "test:warp")
                    .unwrap_or_default()
            ),
            _ => return,
        };
        let _ = ctx.tell(command.player, &answer);
    }
}
