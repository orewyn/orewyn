//! The click events of a sign's text, as vanilla runs them
//! ([ADR-0469](../../../../../docs/adr/ADR-0469-signs-reach-plugins.md)).

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{ClientAction, CustomClick, PlayerCommand, SignClick, Text};

impl State {
    /// Acts on the click events of the face that was clicked, if the sign may. Returns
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
        if clicks.clicks.is_empty() {
            return false;
        }
        if clicks.allowed {
            for click in clicks.clicks {
                self.sign_click(player, pos, click);
            }
        } else {
            let why = Text::translated("sign.click_actions_disabled");
            self.send_command(player, PlayerCommand::ActionBar(why));
        }
        true
    }

    fn sign_click(&mut self, player: EntityId, pos: Pos, click: SignClick) {
        match click {
            SignClick::Command(line) => self.run_sign_command(player, pos, &line),
            SignClick::Dialog(name) => {
                if let Some(id) = self.dialog_id(&name) {
                    self.send_command(player, PlayerCommand::ShowRegistryDialog(id));
                }
            }
            SignClick::InlineDialog(nbt) => {
                self.send_command(
                    player,
                    PlayerCommand::ShowInlineDialog(vec![(String::new(), nbt)]),
                );
            }
            SignClick::Custom { id, payload } => {
                let sign = Some(pos);
                let click = CustomClick { id, payload, sign };
                self.raise_screen(player, ClientAction::CustomClick(click));
            }
        }
    }
}
