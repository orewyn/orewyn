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

    /// [`Self::online_names`] as `list uuids` writes them, with vanilla's words.
    pub(super) fn online_names_and_ids(&self, viewer: Option<EntityId>) -> Vec<String> {
        let players = self.named_players(viewer);
        let mut names: Vec<String> = players
            .filter_map(|p| Some(format!("{} ({})", self.player_name(p), self.player_id(p)?)))
            .collect();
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

    /// The players that the word of an `offline_player` argument means: those that a
    /// selector finds, or else the one of that name, online or not.
    fn profiles(&mut self, by: &Source, word: &str) -> Vec<(Uuid, String, Option<EntityId>)> {
        if !word.starts_with('@') {
            return self.named(by, word).into_iter().collect();
        }
        let found = self.targets(by, word);
        let profile = |p| Some((self.player_id(p)?, self.player_name(p), Some(p)));
        found.into_iter().filter_map(profile).collect()
    }

    /// The names that the word means, for a command that takes a name off a list: those
    /// of the players that a selector finds, or else the word, which need not be online.
    pub(super) fn profile_names(&mut self, by: &Source, word: &str) -> Vec<String> {
        if !word.starts_with('@') {
            return vec![word.to_owned()];
        }
        let found = self.targets(by, word);
        found.into_iter().map(|p| self.player_name(p)).collect()
    }

    /// Changes a list for each of `whom`, says `done` of each that changed it, and
    /// `unchanged` if none did. Says nothing for nobody: why was said already.
    pub(super) fn change_each<T>(
        &mut self,
        by: &Source,
        whom: Vec<T>,
        unchanged: &str,
        mut done: impl FnMut(&mut Self, T) -> Option<String>,
    ) {
        if whom.is_empty() {
            return;
        }
        let mut changed = 0;
        for one in whom {
            if let Some(message) = done(self, one) {
                changed += 1;
                self.success(by, &message);
            }
        }
        if changed == 0 {
            self.reply(by, unchanged);
        } else {
            self.result(changed);
        }
    }

    /// Tells plugins and the client that a player's level changed.
    pub(crate) fn set_level(&mut self, player: EntityId, level: u8) {
        self.worlds.set_client(player, |r| r.operator = level);
        self.send_tree(player);
    }
}

pub(super) fn op(st: &mut State, by: &Source, i: &Invocation) {
    let whom = st.profiles(by, i.arg("name"));
    let unchanged = "Nothing changed. The player already is an operator";
    st.change_each(by, whom, unchanged, |st, (id, name, player)| {
        if st.commands.access.level(id) > 0 {
            return None;
        }
        let level = st.commands.access.live().operator_level();
        st.commands.access.op(id, &name, level);
        if let Some(p) = player {
            st.set_level(p, level);
        }
        Some(format!("Made {name} a server operator"))
    });
}

pub(super) fn deop(st: &mut State, by: &Source, i: &Invocation) {
    let names = st.profile_names(by, i.arg("name"));
    let unchanged = "Nothing changed. The player is not an operator";
    st.change_each(by, names, unchanged, |st, name| {
        let id = st.commands.access.deop(&name)?;
        if let Some(p) = st.players.get(&id).copied() {
            st.set_level(p, 0);
        }
        Some(format!("Made {name} no longer a server operator"))
    });
}

fn whitelist_add(st: &mut State, by: &Source, word: &str) {
    let whom = st.profiles(by, word);
    st.change_each(
        by,
        whom,
        "Player is already whitelisted",
        |st, (id, name, _)| {
            let added = st.commands.access.whitelist_add(id, &name);
            added.then(|| format!("Added {name} to the whitelist"))
        },
    );
}

fn whitelist_remove(st: &mut State, by: &Source, word: &str) {
    let names = st.profile_names(by, word);
    st.change_each(by, names, "Player is not whitelisted", |st, name| {
        let removed = st.commands.access.whitelist_remove(&name);
        removed.then(|| format!("Removed {name} from the whitelist"))
    });
}

pub(super) fn whitelist(st: &mut State, by: &Source, i: &Invocation) {
    let access = std::sync::Arc::clone(&st.commands.access);
    // `Err` is a failure, which changed nothing.
    let done: Result<&str, String> = match i.syntax {
        0 => {
            access.set_whitelist(true);
            Ok("Whitelist is now turned on")
        }
        1 => {
            access.set_whitelist(false);
            Ok("Whitelist is now turned off")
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
            .map(|()| "Reloaded the whitelist")
            .map_err(|e| format!("The whitelist was not reloaded: {e}")),
        4 => return whitelist_add(st, by, i.arg("name")),
        _ => return whitelist_remove(st, by, i.arg("name")),
    };
    match done {
        Ok(message) => st.success(by, message),
        Err(why) => st.reply(by, &why),
    }
}
