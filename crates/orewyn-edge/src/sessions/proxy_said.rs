//! What plugins say of a proxy's commands, for each connection.

use super::Sessions;
use crate::model::command::ProxySaid;
use crate::protocol::Uuid;

impl Sessions {
    /// Takes what a game instance says of the proxy's commands for `player`.
    pub(crate) fn say(&self, player: Uuid, said: ProxySaid) {
        if let Some(now) = self.lock().get_mut(&player) {
            now.said = Some(said);
        }
    }

    /// An external instance sent `player` a tree: nobody says anything of the proxy's
    /// commands, unless a game instance did before.
    pub(crate) fn heard(&self, player: Uuid) {
        if let Some(now) = self.lock().get_mut(&player) {
            now.said.get_or_insert_default();
        }
    }

    /// Whether `player` may run the proxy's command `name`: what plugins say, or else
    /// `by_level`. Never before the first tree, which could deny it.
    pub(crate) fn may(&self, player: Uuid, name: &str, by_level: bool) -> bool {
        let current = self.lock();
        let said = current.get(&player).and_then(|now| now.said.as_ref());
        said.is_some_and(|said| said.get(name).copied().unwrap_or(by_level))
    }
}
