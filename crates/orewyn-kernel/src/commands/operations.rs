//! `save-all`, `save-off`, `save-on`, `setidletimeout` and `defaultgamemode`, with vanilla's
//! messages.

use crate::model::command::Invocation;
use crate::model::{GameMode, Setting};

use super::Source;
use super::beside::{Held, Reply};
use crate::kernel::saving::Asker;
use crate::kernel::tick::State;

const SAVING: &str = "Saving the game (this may take a moment!)";
const SAVED: &str = "Saved the game";
const NOT_SAVED: &str = "Unable to save the game (is there enough disk space?)";

/// Saves everything beside the ticks and answers when it is written, so `flush` adds nothing.
/// A function, whose next line must see the save, waits for it instead.
pub(super) fn save_all(st: &mut State, by: &Source, _: &Invocation) {
    st.answer(by, SAVING);
    if by.player.is_some() && !st.functions.inside() {
        st.ask_save(Asker::Command {
            by: Box::new(by.clone()),
            reply: None,
        });
    } else if st.may_answer_later(false) {
        st.held = Some(Held::Save(Box::new(by.clone())));
    } else if st.save_now() {
        st.success(by, SAVED);
    } else {
        st.reply(by, NOT_SAVED);
    }
}

pub(super) fn save_off(st: &mut State, by: &Source, _: &Invocation) {
    if !st.autosaves() {
        return st.reply(by, "Saving is already turned off");
    }
    st.commands.access.live().set(Setting::Autosave(false));
    st.success(by, "Automatic saving is now disabled");
}

pub(super) fn save_on(st: &mut State, by: &Source, _: &Invocation) {
    if st.autosaves() {
        return st.reply(by, "Saving is already turned on");
    }
    st.commands.access.live().set(Setting::Autosave(true));
    st.success(by, "Automatic saving is now enabled");
}

pub(super) fn set_idle_timeout(st: &mut State, by: &Source, i: &Invocation) {
    // The grammar allows only whole numbers from 0.
    let Ok(minutes) = i.arg("minutes").parse::<u32>() else {
        return;
    };
    let live = st.commands.access.live();
    live.set(Setting::PlayerIdleTimeout(minutes));
    let message = if minutes == 0 {
        "The player idle timeout is now disabled".to_owned()
    } else {
        format!("The player idle timeout is now {minutes} minute(s)")
    };
    st.success(by, &message);
}

pub(super) fn default_game_mode(st: &mut State, by: &Source, i: &Invocation) {
    let Some(mode) = GameMode::parse(i.arg("mode")) else {
        return;
    };
    st.set_default_game_mode(mode);
    let title = match mode {
        GameMode::Survival => "Survival",
        GameMode::Creative => "Creative",
        GameMode::Adventure => "Adventure",
        GameMode::Spectator => "Spectator",
    };
    st.success(by, &format!("The default game mode is now {title} Mode"));
}

impl State {
    /// Ends a `save-all` whose save is written.
    pub(crate) fn save_answered(&mut self, by: &Source, reply: Reply, complete: bool) {
        // RCON gets one answer, so the first line goes with it.
        let first = reply.is_some().then_some(SAVING);
        self.answer_later(reply, |st| {
            if let Some(first) = first {
                st.add_answer(first);
            }
            if complete {
                st.success(by, SAVED);
            } else {
                st.reply(by, NOT_SAVED);
            }
        });
    }

    /// Sets the game mode of new players, for `/defaultgamemode` and for plugins, and
    /// keeps it in the save of the default world.
    pub(crate) fn set_default_game_mode(&mut self, mode: GameMode) {
        let world = self.worlds.default_world();
        let slot = self.commands.rules.get(world);
        if let Some(Err(e)) = slot.map(|s| s.saved.set_default_game_mode(mode)) {
            tracing::warn!(
                minecraft.world.id = %world,
                exception.message = %e,
                "the default game mode was not saved"
            );
        }
        let live = self.commands.access.live();
        live.set(Setting::GameMode(mode));
        // With `force-gamemode` the players who are online take it too, as in vanilla.
        if live.world.force_game_mode() {
            let online: Vec<_> = self.players.values().copied().collect();
            for player in online {
                self.join_game_mode(player, true);
            }
        }
    }
}
