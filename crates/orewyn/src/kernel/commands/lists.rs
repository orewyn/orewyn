//! `whitelist`, `op` and `deop`.

use crate::model::command::{ArgKind, Invocation};
use uuid::Uuid;

use super::Source;
use super::lookup::Away;
use crate::kernel::players::PROFILE;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// The names of the players online that `viewer` is told, sorted.
    pub(crate) fn online_names(&self, viewer: Option<EntityId>) -> Vec<String> {
        let players = self.named_players(viewer);
        let mut names: Vec<String> = players.map(|p| self.player_name(p)).collect();
        names.sort();
        names
    }

    pub(crate) fn player_id(&self, player: EntityId) -> Option<Uuid> {
        let row = self.store.get(player, PROFILE)?;
        Uuid::from_slice(row.get(..16)?).ok()
    }

    /// The ID of a player who is not online, if the name alone gives it.
    pub(crate) fn offline_player(&self, name: &str) -> Option<Uuid> {
        let valid = !name.is_empty() && name.len() <= 16 && !name.starts_with('@');
        self.commands
            .offline_id
            .filter(|_| valid)
            .map(|id| id(name))
    }

    /// The ID and name of the one player that a word names.
    fn named(&mut self, by: &Source, word: &str) -> Option<(Uuid, String, Option<EntityId>)> {
        let found = match self.find(by, &ArgKind::Player, word) {
            Ok(found) => found,
            Err(why) => {
                self.reply(by, &why);
                return None;
            }
        };
        if let Some(&p) = found.first() {
            return Some((self.player_id(p)?, self.player_name(p), Some(p)));
        }
        match self.away(word) {
            Away::Known(id, name) => return Some((id, name, None)),
            Away::Asked => {}
            Away::Refused(why) => self.reply(by, &why),
        }
        None
    }

    /// Tells plugins and the client that a player's level changed.
    pub(crate) fn set_level(&mut self, player: EntityId, level: u8) {
        self.worlds.set_client(player, |r| r.operator = level);
        self.send_tree(player);
    }
}

pub(super) fn op(st: &mut State, by: &Source, i: &Invocation) {
    let Some((id, name, player)) = st.named(by, i.arg("name")) else {
        return;
    };
    if st.commands.access.level(id) > 0 {
        return st.reply(by, "Nothing changed. The player already is an operator");
    }
    let level = st.commands.access.live().operator_level();
    st.commands.access.op(id, &name, level);
    if let Some(p) = player {
        st.set_level(p, level);
    }
    st.success(by, &format!("Made {name} a server operator"));
}

pub(super) fn deop(st: &mut State, by: &Source, i: &Invocation) {
    let name = i.arg("name");
    let Some(id) = st.commands.access.deop(name) else {
        return st.reply(by, "Nothing changed. The player is not an operator");
    };
    let online = st.players.get(&id).copied();
    if let Some(p) = online {
        st.set_level(p, 0);
    }
    st.success(by, &format!("Made {name} no longer a server operator"));
}

pub(super) fn whitelist(st: &mut State, by: &Source, i: &Invocation) {
    let access = std::sync::Arc::clone(&st.commands.access);
    let name = i.arg("name");
    // `Err` is a failure, which changed nothing.
    let done: Result<String, String> = match i.syntax {
        0 => {
            access.set_whitelist(true);
            Ok("Whitelist is now turned on".to_owned())
        }
        1 => {
            access.set_whitelist(false);
            Ok("Whitelist is now turned off".to_owned())
        }
        2 => {
            let names = access.whitelisted();
            let count = names.len();
            let names = names.join(", ");
            return st.answer(
                by,
                &format!("There are {count} whitelisted players: {names}"),
            );
        }
        3 => access
            .reload_whitelist()
            .map(|()| "Reloaded the whitelist".to_owned())
            .map_err(|e| format!("The whitelist was not reloaded: {e}")),
        4 => {
            let Some((id, name, _)) = st.named(by, name) else {
                return;
            };
            if access.whitelist_add(id, &name) {
                Ok(format!("Added {name} to the whitelist"))
            } else {
                Err("Player is already whitelisted".to_owned())
            }
        }
        _ if access.whitelist_remove(name) => Ok(format!("Removed {name} from the whitelist")),
        _ => Err("Player is not whitelisted".to_owned()),
    };
    match done {
        Ok(message) => st.success(by, &message),
        Err(why) => st.reply(by, &why),
    }
}
