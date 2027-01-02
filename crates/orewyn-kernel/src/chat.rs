//! Chat: the defaults of `orewyn:player/chat` and the delivery of a message
//! to its recipients ([ADR-0155](../../../docs/adr/ADR-0155-unsigned-chat.md),
//! [ADR-2622](../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).

mod held;
mod line;

pub(crate) use held::Held;

use line::{FORMAT, line_of};

use crate::model::{ChatLine, ChatMessage, ClientAction, ClusterSaid, PlayerCommand, Text};
use orewyn_contracts::logs::{self, Quote};

use crate::kernel::events::resolve::Defaults;
use crate::kernel::events::state::Work;
use crate::kernel::events::wire::{ClientEvent, Datum};
use crate::kernel::players::PROFILE;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// The name of a player, empty for an entity that is no player.
    pub(crate) fn player_name(&self, player: EntityId) -> String {
        let listed = self.roster.name(player).map(str::to_owned);
        // One who is leaving is off the list, and their name is still read.
        listed.unwrap_or_else(|| self.profile_name(player))
    }

    /// The name in the profile of `player`, empty for an entity that is no player.
    pub(crate) fn profile_name(&self, player: EntityId) -> String {
        let world = self.members.get(&player).map_or("", String::as_str);
        let name = self
            .staged
            .get(&self.store, world, (player, PROFILE))
            .and_then(|row| row.get(16..))
            .unwrap_or_default();
        let end = name.iter().position(|b| *b == 0).unwrap_or(name.len());
        String::from_utf8_lossy(name.get(..end).unwrap_or_default()).into_owned()
    }

    /// Every player, in the order of their UUIDs.
    pub(super) fn everyone(&self) -> Vec<EntityId> {
        self.players.values().copied().collect()
    }

    /// Every player receives the message by default.
    pub(crate) fn chat_defaults(&self, e: &ClientEvent) -> Defaults {
        let mut d = Defaults::default();
        let ClientAction::Chat(said) = &e.action else {
            return d;
        };
        // Plugins learn the ID here, and may name it later to remove it.
        let sender = self.handles.resolve(e.player);
        if let Some(sender) = sender.and_then(|p| self.uuid_of(p)) {
            self.worlds.keep_message(sender, said);
        }
        d.one
            .insert("message".into(), Datum::Str(said.text.clone()));
        d.one
            .insert("format".into(), Datum::Text(Text::plain(FORMAT)));
        let everyone = self
            .everyone()
            .into_iter()
            .map(|p| Datum::Player(self.handles.ensure(p)))
            .collect();
        d.many.insert("recipients".into(), everyone);
        d
    }

    /// Sends what a plugin says to one player, or to all for `None`.
    pub(crate) fn send_to(&mut self, player: Option<EntityId>, command: PlayerCommand) {
        match player {
            Some(player) if self.clients.contains_key(&player) => {
                self.send_command(player, command);
            }
            Some(_) => {}
            None => {
                for player in self.everyone() {
                    self.send_command(player, command.clone());
                }
            }
        }
    }

    /// Shows a line to the recipients. All chat goes through here, so that a
    /// cluster can carry it further.
    pub(crate) fn deliver_chat(&mut self, recipients: &[EntityId], line: &ChatLine) {
        // A plugin can write a chat line with `say`, or rewrite one in a decision.
        let plain = line.line.to_plain();
        if let Some(plain) = logs::quote(&self.asked.by, Quote::Report, plain) {
            tracing::info!(target: "orewyn::chat", "{plain}");
        }
        for p in recipients {
            self.send_command(*p, PlayerCommand::Chat(Box::new(line.clone())));
        }
    }

    /// Shows a line to every player of this instance and, on a game instance
    /// with a service instance, to the players of the others
    /// ([ADR-0473](../../../docs/adr/ADR-0473-chat-goes-through-the-service-instance.md)).
    fn deliver_to_cluster(&mut self, line: &ChatLine) {
        self.deliver_chat(&self.everyone(), line);
        let Some(cluster) = &self.commands.cluster else {
            return;
        };
        let mut line = line.line.clone();
        // A click would reach the plugins of the other instance.
        line.drop_plugin_clicks();
        if cluster.try_send(ClusterSaid::Chat(line)).is_err() {
            tracing::warn!("a chat line stays on this instance: too many wait");
        }
    }

    /// The line of a message of the player `sender`.
    fn chat_line(
        &mut self,
        sender: EntityId,
        said: &ChatMessage,
        message: &str,
        format: &Text,
    ) -> ChatLine {
        let name = self.player_name(sender);
        let uuid = self.players.iter().find(|(_, e)| **e == sender);
        let uuid = uuid.map_or_else(uuid::Uuid::nil, |(uuid, _)| *uuid);
        line_of(uuid, &name, said, message, format)
    }

    /// A message that no plugin watches.
    pub(crate) fn chat_now(&mut self, player: EntityId, said: &ChatMessage) {
        let line = self.chat_line(player, said, &said.text, &Text::plain(FORMAT));
        self.deliver_to_cluster(&line);
    }

    /// A message with the result of its event.
    pub(crate) fn finish_chat(&mut self, e: &ClientEvent, work: &Work) {
        let res = &work.resolution;
        let ClientAction::Chat(said) = &e.action else {
            return;
        };
        let Some(sender) = self.handles.resolve(e.player) else {
            return;
        };
        let (mut message, mut format) = (said.text.clone(), Text::plain(FORMAT));
        // Only decided fields are in the result. A set that the decisions
        // emptied has no field either, only its winners.
        let decided = res.winners.contains_key("recipients");
        let mut recipients = if decided { Vec::new() } else { self.everyone() };
        for f in &res.fields {
            match (f.field.as_str(), f.values.first()) {
                ("message", Some(Datum::Str(s))) => message.clone_from(s),
                ("format", Some(Datum::Text(t))) => format = t.clone(),
                ("recipients", _) => {
                    recipients = f
                        .values
                        .iter()
                        .filter_map(|v| match v {
                            Datum::Player(h) => self.handles.resolve(*h),
                            _ => None,
                        })
                        .collect();
                }
                _ => {}
            }
        }
        let line = self.chat_line(sender, said, &message, &format);
        // A plugin that says who reads a line means players of this instance.
        // One that did not answer may have meant to say so
        // ([ADR-3197](../../../docs/adr/ADR-3197-a-line-stays-when-its-readers-are-unknown.md)).
        if decided || work.unanswered.iter().any(|(_, f)| f == "recipients") {
            self.deliver_chat(&recipients, &line);
        } else {
            self.deliver_to_cluster(&line);
        }
    }
}
