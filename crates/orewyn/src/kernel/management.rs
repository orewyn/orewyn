//! The calls of the management protocol, answered at the start of a tick.

mod lists;
mod settings;

use crate::model::{
    Kick, ManagedPlayer, ManagementCall, ManagementReply, Message, Notice, PlayerCommand,
    PlayerRef, SystemMessage,
};
use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

/// Vanilla's reason when a kick names none.
const KICKED: &str = "multiplayer.disconnect.kicked";
const NOT_WHITELISTED: &str = "multiplayer.disconnect.not_whitelisted";

impl State {
    /// Answers a call of the management protocol.
    pub(crate) fn manage(&mut self, call: ManagementCall) -> ManagementReply {
        match call {
            ManagementCall::Status => {
                let mut players: Vec<ManagedPlayer> = self
                    .players
                    .values()
                    .filter_map(|p| self.managed(*p))
                    .collect();
                players.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
                ManagementReply::Players(players)
            }
            ManagementCall::Kick(kicks) => ManagementReply::Kicked(self.kick_all(kicks)),
            ManagementCall::Allowlist(call) => self.manage_allowlist(call),
            ManagementCall::Operators(call) => self.manage_operators(call),
            ManagementCall::Bans(call) => self.manage_bans(call),
            ManagementCall::IpBans(call) => self.manage_ip_bans(call),
            ManagementCall::Save => ManagementReply::Done(self.save_now()),
            ManagementCall::Stop => {
                self.stats.request_stop();
                ManagementReply::Done(true)
            }
            ManagementCall::SystemMessage(message) => {
                self.system_message(&message);
                ManagementReply::Done(true)
            }
            ManagementCall::GameRules => ManagementReply::Rules(self.default_rules()),
            ManagementCall::UpdateGameRule(rule) => self.update_rule(&rule),
            ManagementCall::Setting(name) => self.setting(name),
            ManagementCall::SetSetting(setting) => self.change_setting(setting),
            ManagementCall::Difficulty(None) => self.default_difficulty(),
            ManagementCall::Difficulty(Some(all)) => self.set_every_difficulty(all),
        }
    }

    /// Shows a message to the players it names, or to every player.
    fn system_message(&mut self, system: &SystemMessage) {
        let to: Vec<EntityId> = match &system.receiving_players {
            Some(named) => named.iter().filter_map(|p| self.online(p)).collect(),
            None => self.players.values().copied().collect(),
        };
        let command = PlayerCommand::SystemMessage {
            message: system.message.clone(),
            overlay: system.overlay,
        };
        for player in to {
            self.send_command(player, command.clone());
        }
    }

    /// Tells the clients of the management protocol.
    pub(crate) fn notify(&self, notice: Notice) {
        self.commands.access.notices().send(vec![notice]);
    }

    /// Tells management clients that a player entered or left.
    pub(crate) fn notify_presence(&self, player: EntityId, notice: fn(ManagedPlayer) -> Notice) {
        if let Some(player) = self.managed(player) {
            self.notify(notice(player));
        }
    }

    fn managed(&self, player: EntityId) -> Option<ManagedPlayer> {
        Some(ManagedPlayer {
            id: self.player_id(player)?,
            name: self.player_name(player),
        })
    }

    /// The player online that a client means: by ID, or by name without one.
    pub(crate) fn online(&self, of: &PlayerRef) -> Option<EntityId> {
        match (of.id, &of.name) {
            (Some(id), _) => self.players.get(&id).copied(),
            (None, Some(name)) => self
                .players
                .values()
                .copied()
                .find(|p| self.player_name(*p).eq_ignore_ascii_case(name)),
            (None, None) => None,
        }
    }

    /// The ID and name of the player that a client means, if they can be
    /// known: online, on a list, or, in offline mode, from the name. Mojang is
    /// not asked.
    fn resolve(&self, of: &PlayerRef) -> Option<ManagedPlayer> {
        if let Some(player) = self.online(of).and_then(|p| self.managed(p)) {
            return Some(player);
        }
        // A name of vanilla has at most 16 characters.
        let name = of
            .name
            .as_deref()
            .filter(|n| !n.is_empty() && n.len() <= 16);
        let listed = self.commands.access.known(of.id, name);
        if listed.is_some() {
            return listed;
        }
        let name = name?;
        let id: Uuid = of.id.or_else(|| self.offline_player(name))?;
        Some(ManagedPlayer {
            id,
            name: name.to_owned(),
        })
    }

    /// Disconnects the players that `enforce-whitelist` sends away, after the
    /// whitelist or its settings changed.
    pub(crate) fn kick_unlisted(&mut self) {
        let access = &self.commands.access;
        if !access.live().take_recheck() {
            return;
        }
        let unlisted = self.players.iter().filter(|(id, _)| access.unlisted(**id));
        let unlisted: Vec<EntityId> = unlisted.map(|(_, p)| *p).collect();
        for player in unlisted {
            self.disconnect(player, Message::key(NOT_WHITELISTED));
        }
    }

    /// Sends a player away who was taken off the enforced whitelist between the
    /// login check and the join. An operator may still join.
    pub(crate) fn turn_away(&mut self, uuid: Uuid) {
        let access = &self.commands.access;
        if access.unlisted(uuid)
            && access.level(uuid) == 0
            && let Some(player) = self.players.get(&uuid).copied()
        {
            self.disconnect(player, Message::key(NOT_WHITELISTED));
        }
    }

    fn disconnect(&mut self, player: EntityId, why: Message) {
        self.apply_client(player, ClientOp::Disconnect(why));
    }

    fn kick_all(&mut self, kicks: Vec<Kick>) -> Vec<PlayerRef> {
        let mut kicked = Vec::new();
        for kick in kicks {
            if let Some(player) = self.online(&kick.player) {
                let why = kick.message.unwrap_or_else(|| Message::key(KICKED));
                self.disconnect(player, why);
                kicked.push(kick.player);
            }
        }
        kicked
    }
}
