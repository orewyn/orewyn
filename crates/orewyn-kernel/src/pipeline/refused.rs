//! A text for another plugin that a plugin refused: the one that asked hears that no answer
//! comes, so that it can ask again.

use crate::kernel::events::wire::ClientEvent;
use crate::kernel::tick::State;
use crate::model::{AnswerRefused, ClientAction, RefusedScreen};

impl State {
    /// Raises `orewyn:player/answer-refused` for a cancelled action that is the answer to a
    /// plugin's screen.
    pub(super) fn refuse_answer(&mut self, e: &ClientEvent) {
        let (plugin, screen) = match &e.action {
            ClientAction::MenuText(t) => (&t.menu.plugin, RefusedScreen::Menu(t.menu.number)),
            ClientAction::DialogAnswer(a) => {
                (&a.dialog.plugin, RefusedScreen::Dialog(a.dialog.number))
            }
            ClientAction::SignAnswer(a) => (&a.plugin, RefusedScreen::Sign(a.editor)),
            _ => return,
        };
        let refused = AnswerRefused {
            plugin: plugin.clone(),
            screen,
        };
        if let Some(player) = self.handles.resolve(e.player) {
            self.raise_screen(player, ClientAction::AnswerRefused(refused));
        }
    }
}
