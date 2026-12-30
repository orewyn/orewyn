//! What a client types: chat. Vanilla's limits apply before anything reaches
//! the kernel ([ADR-0155](../../../../docs/adr/ADR-0155-unsigned-chat.md)).

use std::time::Instant;

use crate::model::{ChatMessage, ClientAction};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::types::GameType;

/// What vanilla adds to the spam count for each message.
const COST: u32 = 20;
/// What a request for completions adds, and the count at which it disconnects. A client
/// sends one with each key typed, so 20 a second never add up and a burst of 500 fits
/// ([ADR-0532](../../../../docs/adr/ADR-0532-throttle-command-suggestions.md)).
const SUGGESTION_COST: u32 = 1;
const SUGGESTION_LIMIT: u32 = 500;
/// The count falls by one in each tick.
const TICK_MS: u128 = 50;

/// The count at which a player is disconnected, from a `*-spam-threshold-seconds`
/// key; 0 is no limit.
const fn limit(seconds: u32) -> u32 {
    seconds.saturating_mul(20)
}

/// Vanilla's spam counter.
#[derive(Debug, Clone, Copy)]
struct Throttle {
    cost: u32,
    limit: u32,
    count: u32,
    since: Instant,
}

impl Throttle {
    fn new(cost: u32, limit: u32, now: Instant) -> Self {
        Self {
            cost,
            limit,
            count: 0,
            since: now,
        }
    }

    /// Counts one message; false if it is one too many.
    fn add(&mut self, now: Instant) -> bool {
        let ticks = now.duration_since(self.since).as_millis() / TICK_MS;
        let ticks = u32::try_from(ticks).unwrap_or(u32::MAX);
        if ticks > 0 {
            self.count = self.count.saturating_sub(ticks);
            self.since = now;
        }
        self.count = self.count.saturating_add(self.cost);
        self.limit == 0 || self.count < self.limit
    }
}

/// What to do with a chat packet.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Screened {
    /// Give the kernel this.
    Act(ClientAction),
    /// Disconnect with this translation key.
    Kick(&'static str),
}

/// The checks of one connection. Chat and commands count apart, as in vanilla, and
/// so do requests for completions.
#[derive(Debug)]
pub(crate) struct ChatGate {
    chat: Throttle,
    commands: Throttle,
    suggestions: Throttle,
}

/// A section sign or a control character, which vanilla refuses.
pub(crate) const fn illegal_char(c: char) -> bool {
    matches!(c, '\0'..='\u{1f}' | '\u{7f}' | '\u{a7}')
}

fn illegal(text: &str) -> bool {
    text.chars().any(illegal_char)
}

impl ChatGate {
    pub(crate) fn new(chat_seconds: u32, command_seconds: u32, now: Instant) -> Self {
        Self {
            chat: Throttle::new(COST, limit(chat_seconds), now),
            commands: Throttle::new(COST, limit(command_seconds), now),
            suggestions: Throttle::new(SUGGESTION_COST, SUGGESTION_LIMIT, now),
        }
    }

    /// Screens a packet; `None` for one that is not typed text. Operators are
    /// not throttled.
    pub(crate) fn screen(
        &mut self,
        packet: &Serverbound,
        operator: bool,
        now: Instant,
    ) -> Option<Screened> {
        let (throttle, text, action) = match packet {
            Serverbound::Chat(c) => {
                let message = ChatMessage::plain(c.message.as_str());
                (
                    &mut self.chat,
                    c.message.as_str(),
                    ClientAction::Chat(message),
                )
            }
            Serverbound::ChatCommand(c) => {
                let line = c.command.as_str().to_owned();
                (
                    &mut self.commands,
                    c.command.as_str(),
                    ClientAction::Command(line.into()),
                )
            }
            Serverbound::ChatCommandSigned(c) => {
                let line = c.command.as_str().to_owned();
                (
                    &mut self.commands,
                    c.command.as_str(),
                    ClientAction::Command(line.into()),
                )
            }
            // The client's game mode switcher (F3+F4) asks for the command it
            // stands for, so the same permission decides.
            Serverbound::ChangeGameMode(c) => {
                let mode = match c.mode {
                    GameType::Survival => "survival",
                    GameType::Creative => "creative",
                    GameType::Adventure => "adventure",
                    GameType::Spectator => "spectator",
                };
                let line = format!("gamemode {mode}");
                let kick = Self::check(&mut self.commands, &line, operator, now);
                return Some(kick.map_or_else(
                    || Screened::Act(ClientAction::Command(line.into())),
                    Screened::Kick,
                ));
            }
            Serverbound::CommandSuggestion(c) => {
                let line = c.command.as_str().to_owned();
                (
                    &mut self.suggestions,
                    c.command.as_str(),
                    ClientAction::Suggest { id: c.id.0, line },
                )
            }
            _ => return None,
        };
        Some(
            Self::check(throttle, text, operator, now)
                .map_or_else(|| Screened::Act(action), Screened::Kick),
        )
    }

    fn check(
        throttle: &mut Throttle,
        text: &str,
        operator: bool,
        now: Instant,
    ) -> Option<&'static str> {
        if illegal(text) {
            return Some("multiplayer.disconnect.illegal_characters");
        }
        (!throttle.add(now) && !operator).then_some("disconnect.spam")
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use orewyn_model::clock::{Clock as _, ManualClock};

    use super::*;

    #[test]
    fn the_tenth_message_at_once_is_spam_and_time_forgives() {
        let start = ManualClock::new(SystemTime::UNIX_EPOCH).now();
        let mut t = Throttle::new(COST, limit(10), start);
        assert!((0..9).all(|_| t.add(start)));
        assert!(!t.add(start));
        assert!(t.add(start + Duration::from_secs(10)));
    }

    #[test]
    fn formatting_signs_and_control_characters_are_refused() {
        assert!(illegal("\u{a7}cred"));
        assert!(illegal("a\nb"));
        assert!(!illegal("plain <red> text"));
    }
}
