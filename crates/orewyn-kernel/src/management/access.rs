//! What a change of the access lists does to the players who are online.

use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Message;

const NOT_WHITELISTED: &str = "multiplayer.disconnect.not_whitelisted";

impl State {
    /// Disconnects the players whom the lists or their settings now send
    /// away, and gives each one who stays the operator level of the list: the
    /// change may come from another instance of the cluster.
    pub(crate) fn recheck_access(&mut self) {
        if !self.commands.access.live().take_recheck() {
            return;
        }
        let players: Vec<(Uuid, EntityId)> = self.players.iter().map(|(id, p)| (*id, *p)).collect();
        for (uuid, player) in players {
            self.hold_to_lists(uuid, player, false);
        }
    }

    /// Looks again at a player who has just joined: a ban or a removal from
    /// the enforced whitelist may have come after the login check. An operator
    /// may still join past the whitelist.
    pub(crate) fn turn_away(&mut self, uuid: Uuid) {
        if let Some(player) = self.players.get(&uuid).copied() {
            self.hold_to_lists(uuid, player, true);
        }
    }

    /// Disconnects a player whom a list sends away, or gives it the level of the list.
    fn hold_to_lists(&mut self, uuid: Uuid, player: EntityId, operators_stay: bool) {
        let address = self.addresses.get(&player).copied();
        let access = &self.commands.access;
        let level = access.level(uuid);
        if let Some(why) = access.banned(uuid, address) {
            self.disconnect(player, Message::key(why));
        } else if access.unlisted(uuid) && !(operators_stay && level > 0) {
            self.disconnect(player, Message::key(NOT_WHITELISTED));
        } else if self.level_of(player) != level {
            self.set_level(player, level);
        }
    }
}
