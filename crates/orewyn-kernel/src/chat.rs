//! Chat: the defaults of `orewyn:player/chat` and the delivery of a message
//! to its recipients ([ADR-0155](../../../docs/adr/ADR-0155-unsigned-chat.md)).

use crate::model::{ClientAction, ClusterSaid, PlayerCommand, Span, Text};
use orewyn_contracts::logs::{self, Quote};

use crate::kernel::events::resolve::{Defaults, Resolution};
use crate::kernel::events::wire::{ClientEvent, Datum};
use crate::kernel::players::PROFILE;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How a chat line looks when no plugin changes it.
const FORMAT: &str = "<{name}> {message}";

/// Puts the name and the message into a format. Each span is filled in one
/// pass, so a placeholder typed by a player stays as typed, and the player's
/// text takes the style of its span and is never read as markup.
fn render(format: &Text, name: &str, message: &str) -> Text {
    let fill = |span: &Span| {
        let mut out = String::new();
        let mut rest = span.text.as_str();
        while let Some(at) = rest.find('{') {
            let (before, from) = rest.split_at(at);
            out.push_str(before);
            let (value, used) = if from.starts_with("{name}") {
                (name, "{name}".len())
            } else if from.starts_with("{message}") {
                (message, "{message}".len())
            } else {
                ("{", 1)
            };
            out.push_str(value);
            rest = from.get(used..).unwrap_or_default();
        }
        out.push_str(rest);
        Span {
            text: out,
            ..span.clone()
        }
    };
    Text {
        spans: format.spans.iter().map(fill).collect(),
    }
}

impl State {
    /// The name of a player, empty for an entity that is no player.
    pub(crate) fn player_name(&self, player: EntityId) -> String {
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
        let ClientAction::Chat(message) = &e.action else {
            return d;
        };
        d.one
            .insert("message".to_owned(), Datum::Str(message.clone()));
        d.one
            .insert("format".to_owned(), Datum::Text(Text::plain(FORMAT)));
        let everyone = self
            .everyone()
            .into_iter()
            .map(|p| Datum::Player(self.handles.ensure(p)))
            .collect();
        d.many.insert("recipients".to_owned(), everyone);
        d
    }

    /// Shows a line to the recipients. All chat goes through here, so that a
    /// cluster can carry it further.
    pub(crate) fn deliver_chat(&mut self, recipients: &[EntityId], line: &Text) {
        // A plugin can write a chat line with `say`, or rewrite one in a decision.
        if let Some(plain) = logs::quote(&self.asked.by, Quote::Report, line.to_plain()) {
            tracing::info!(target: "orewyn::chat", "{plain}");
        }
        for p in recipients {
            self.send_command(*p, PlayerCommand::Message(line.clone()));
        }
    }

    /// Shows a line to every player of this instance and, on a game instance
    /// with a service instance, to the players of the others
    /// ([ADR-0473](../../../docs/adr/ADR-0473-chat-goes-through-the-service-instance.md)).
    fn deliver_to_cluster(&mut self, line: &Text) {
        self.deliver_chat(&self.everyone(), line);
        let Some(cluster) = &self.commands.cluster else {
            return;
        };
        let mut line = line.clone();
        // A click would reach the plugins of the other instance.
        line.drop_plugin_clicks();
        if cluster.try_send(ClusterSaid::Chat(line)).is_err() {
            tracing::warn!("a chat line stays on this instance: too many wait");
        }
    }

    /// A message that no plugin watches.
    pub(crate) fn chat_now(&mut self, player: EntityId, message: &str) {
        let line = render(&Text::plain(FORMAT), &self.player_name(player), message);
        self.deliver_to_cluster(&line);
    }

    /// A message with the result of its event.
    pub(crate) fn finish_chat(&mut self, e: &ClientEvent, res: &Resolution) {
        let ClientAction::Chat(typed) = &e.action else {
            return;
        };
        let Some(sender) = self.handles.resolve(e.player) else {
            return;
        };
        let (mut message, mut format) = (typed.clone(), Text::plain(FORMAT));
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
        let line = render(&format, &self.player_name(sender), &message);
        // A plugin that says who reads a line means players of this instance.
        if decided {
            self.deliver_chat(&recipients, &line);
        } else {
            self.deliver_to_cluster(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_is_put_in_the_format_as_it_is() {
        let line = render(&Text::plain(FORMAT), "Ann", "a {name} <red> b");
        assert_eq!(line.to_plain(), "<Ann> a {name} <red> b");
    }
}
