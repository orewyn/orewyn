//! What a client types: chat. Vanilla's limits apply before anything reaches
//! the kernel ([ADR 0150](../../../../docs/adr/0150-unsigned-chat.md)).

use std::time::Instant;

use loam_model::ClientAction;
use loam_protocol::generated::play::Serverbound;

/// What vanilla adds to the spam count for each message.
const COST: u32 = 20;
/// The count at which vanilla disconnects a player.
const LIMIT: u32 = 200;
/// The count falls by one in each tick.
const TICK_MS: u128 = 50;

/// Vanilla's spam counter.
#[derive(Debug, Clone, Copy)]
struct Throttle {
    count: u32,
    since: Instant,
}

impl Throttle {
    fn new(now: Instant) -> Self {
        Self {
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
        self.count = self.count.saturating_add(COST);
        self.count < LIMIT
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

/// The checks of one connection. Chat and commands count apart, as in vanilla.
#[derive(Debug)]
pub(crate) struct ChatGate {
    chat: Throttle,
    commands: Throttle,
}

/// A section sign or a control character, which vanilla refuses.
fn illegal(text: &str) -> bool {
    text.chars()
        .any(|c| c == '\u{a7}' || c < ' ' || c == '\u{7f}')
}

impl ChatGate {
    pub(crate) fn new() -> Self {
        let now = Instant::now();
        Self {
            chat: Throttle::new(now),
            commands: Throttle::new(now),
        }
    }

    /// Screens a packet; `None` for one that is not typed text. Operators are
    /// not throttled.
    pub(crate) fn screen(&mut self, packet: &Serverbound, operator: bool) -> Option<Screened> {
        let (throttle, text, action) = match packet {
            Serverbound::Chat(c) => {
                let message = c.message.as_str().to_owned();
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
                    ClientAction::Command(line),
                )
            }
            Serverbound::ChatCommandSigned(c) => {
                let line = c.command.as_str().to_owned();
                (
                    &mut self.commands,
                    c.command.as_str(),
                    ClientAction::Command(line),
                )
            }
            Serverbound::CommandSuggestion(c) => {
                let line = c.command.as_str().to_owned();
                let action = ClientAction::Suggest { id: c.id.0, line };
                return Some(Screened::Act(action));
            }
            _ => return None,
        };
        Some(
            Self::check(throttle, text, operator, Instant::now())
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
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_tenth_message_at_once_is_spam_and_time_forgives() {
        let start = Instant::now();
        let mut t = Throttle::new(start);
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
