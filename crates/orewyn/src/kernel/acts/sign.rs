//! The text of a sign that a player finished.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::events::wire::PlayerAct;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SignSubmit;

use super::Intent;

const EDIT: &str = "orewyn:player/edit-sign";

impl State {
    /// Holds the text for a plugin that watches. False if none does.
    pub(crate) fn ask_sign(&mut self, player: EntityId, sent: &SignSubmit) -> bool {
        if !self.watched(EDIT) {
            return false;
        }
        let act = PlayerAct::EditSign {
            block: sent.pos,
            front: sent.front,
            lines: sent.lines.to_vec(),
        };
        self.acts.hold(player, act, Intent::Sign);
        true
    }

    /// Sends the sign as it is, over what the client's editor shows.
    pub(super) fn resend_sign(&mut self, world: &str, pos: Pos) {
        let entities = self.blocks.entities.entry(world.to_owned());
        entities.or_default().insert(pos);
    }
}
