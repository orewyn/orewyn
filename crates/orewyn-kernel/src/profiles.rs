//! Gives players the nicknames and skins that others see, and tells the clients
//! ([ADR-3541](../../../docs/adr/ADR-3541-a-nickname-is-the-name-that-others-get.md),
//! [ADR-3723](../../../docs/adr/ADR-3723-plugins-change-the-skin-that-others-see.md)).

use crate::model::board::BoardCommand;
use crate::model::scoreboard::ScoreboardUpdate;
use crate::model::{PlayerCommand, SignedSkin};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ProfileChange;

impl State {
    /// The name that others see: the nickname, or else the account name.
    pub(crate) fn shown_name(&self, player: EntityId) -> String {
        let nick = self.tracking.profiles.nickname(player).map(str::to_owned);
        nick.unwrap_or_else(|| self.player_name(player))
    }

    /// Applies what a plugin asked, unless it was turned off in the meantime.
    pub(crate) fn apply_profile(&mut self, plugin: &str, player: EntityId, change: ProfileChange) {
        if !self.plugin_runs(plugin) || !self.clients.contains_key(&player) {
            return;
        }
        match change {
            ProfileChange::Nickname(name) => self.apply_nickname(plugin, player, name),
            ProfileChange::Skin(skin) => self.reskin(player, skin.map(|skin| (plugin, skin))),
        }
    }

    /// Gives a nickname, unless the name was taken since it was asked.
    fn apply_nickname(&mut self, plugin: &str, player: EntityId, nickname: Option<String>) {
        let refused = |name| self.worlds.nickname_refused(player, name).is_some();
        if nickname.as_deref().is_some_and(refused) {
            tracing::warn!(
                plugin.id = plugin,
                "a nickname was taken since it was asked"
            );
            return;
        }
        let account = self.player_name(player);
        let nickname = nickname.filter(|name| *name != account);
        self.rename(player, nickname.map(|name| (plugin, name)));
    }

    /// Takes away what a plugin that stops had given.
    pub(crate) fn drop_profiles(&mut self, plugin: &str) {
        for player in self.tracking.profiles.nicknames_of(plugin) {
            self.rename(player, None);
        }
        for player in self.tracking.profiles.skins_of(plugin) {
            self.reskin(player, None);
        }
    }

    pub(crate) fn forget_profile(&mut self, player: EntityId) {
        self.rename(player, None);
        self.reskin(player, None);
    }

    /// The entry of the tab list carries the skin, so that is all a client is told.
    fn reskin(&mut self, player: EntityId, new: Option<(&str, SignedSkin)>) {
        let skin = new.as_ref().map(|(_, skin)| skin.clone());
        if !self.tracking.profiles.set_skin(player, new) {
            return;
        }
        self.worlds
            .set_client(player, |row| row.shown_skin.clone_from(&skin));
        self.tracking.tab.changed();
    }

    /// The one who joins as `account` takes the name from whoever wears it, and learns
    /// the nicknames of the others.
    pub(crate) fn join_nicknames(&mut self, player: EntityId, account: &str) {
        for holder in self.tracking.profiles.holders(account) {
            self.rename(holder, None);
        }
        let all: Vec<(EntityId, String)> = (self.tracking.profiles.nicknames())
            .map(|(p, nick)| (p, nick.to_owned()))
            .collect();
        for (other, nickname) in all {
            let account = self.player_name(other);
            let nickname = Some(nickname);
            self.send_board(player, BoardCommand::Alias { account, nickname });
        }
    }

    fn send_board(&mut self, player: EntityId, command: BoardCommand) {
        self.send_command(player, PlayerCommand::Board(Box::new(command)));
    }

    fn rename(&mut self, player: EntityId, new: Option<(&str, String)>) {
        let old = self.tracking.profiles.nickname(player).map(str::to_owned);
        let nickname = new.as_ref().map(|(_, name)| name.clone());
        if !self.tracking.profiles.set_nickname(player, new) {
            return;
        }
        let account = self.player_name(player);
        self.worlds
            .set_client(player, |row| row.nickname.clone_from(&nickname));
        self.tracking.tab.changed();
        self.send_command(player, PlayerCommand::Nickname(nickname.clone()));
        // The scores of the names that changed, which the clients took away.
        let names = [Some(account.clone()), old, nickname.clone()];
        let mut scores = self.worlds.scoreboard_snapshot();
        scores.retain(|update| match update {
            ScoreboardUpdate::Score { holder, .. } => {
                names.iter().flatten().any(|name| name == holder)
            }
            _ => false,
        });
        for other in self.everyone() {
            // A client takes its own name from its login, which stays.
            if other == player {
                continue;
            }
            let account = account.clone();
            let nickname = nickname.clone();
            self.send_board(other, BoardCommand::Alias { account, nickname });
            if !scores.is_empty() {
                self.send_board(other, BoardCommand::Shared(scores.clone()));
            }
        }
    }
}
