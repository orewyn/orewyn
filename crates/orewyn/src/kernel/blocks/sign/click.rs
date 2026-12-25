//! The `run_command` click events of a sign's text, as vanilla's
//! `SignBlockEntity.executeClickCommandsIfPresent`
//! ([ADR i1111](../../../../../../docs/adr/i1111-signs-run-only-built-in-commands.md)).

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{PlayerCommand, Text};

impl State {
    /// Runs the commands of the face that was clicked, if the sign may run any. Returns
    /// whether it has some, which keeps the editor shut.
    pub(super) fn click_sign(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        front: bool,
    ) -> bool {
        let Some(format) = self.container_format(world) else {
            return false;
        };
        let chunks = self.chunks.get(world);
        let nbt = chunks.and_then(|c| c.block_entity(pos)).unwrap_or_default();
        let clicks = format.sign_clicks(nbt, front);
        if clicks.commands.is_empty() {
            return false;
        }
        if clicks.allowed {
            for line in &clicks.commands {
                self.run_sign_command(player, pos, line);
            }
        } else {
            let why = Text::translated("sign.click_actions_disabled");
            self.send_command(player, PlayerCommand::ActionBar(why));
        }
        true
    }
}
