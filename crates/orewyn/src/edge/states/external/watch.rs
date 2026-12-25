//! The few packets that the proxy reads while it carries a player: those that
//! move the client between play and configuration, what the client says about
//! itself, and the command that moves the player on.

use crate::model::ClientInfo;
use crate::protocol::generated::{configuration, play};
use crate::protocol::{Packet, read_varint};

use crate::edge::states::{client_info, configuration as configure};

/// The operator level that may move players, as on a game instance.
const LEVEL: u8 = 2;

/// Where the client of a carried player is.
#[derive(Debug, Default)]
pub(super) struct Watch {
    /// The client is in play, not in configuration.
    playing: bool,
    /// The instance sent the client back to configuration, which the client
    /// has not acknowledged yet.
    leaving: bool,
    /// The instance is between two bundle delimiters: the client holds the
    /// packets back and takes no `start_configuration` of the proxy's.
    bundling: bool,
}

/// What the client said that is for the proxy.
pub(super) enum Said {
    /// Move to this instance: `/instance <name>`.
    Instance(String),
    /// An answer to a cookie request.
    Cookie(Box<play::serverbound::CookieResponse>),
}

impl Watch {
    /// Whether the proxy may take the client out of play now.
    pub(super) const fn in_play(&self) -> bool {
        self.playing && !self.leaving
    }

    /// Whether the proxy may move the client now.
    pub(super) const fn movable(&self) -> bool {
        self.in_play() && !self.bundling
    }

    /// Reads a frame of the instance.
    pub(super) fn instance_sent(&mut self, frame: &[u8]) {
        if !self.in_play() {
            return;
        }
        let mut body = frame;
        match read_varint(&mut body) {
            Ok(play::clientbound::StartConfiguration::ID) => self.leaving = true,
            Ok(play::clientbound::BundleDelimiter::ID) => self.bundling = !self.bundling,
            _ => {}
        }
    }

    /// Reads a frame of the client, whose settings go into `info`. A packet
    /// that the proxy cannot read is the instance's to judge.
    pub(super) fn client_sent(
        &mut self,
        frame: &[u8],
        level: u8,
        info: &mut ClientInfo,
    ) -> Option<Said> {
        let mut body = frame;
        let id = read_varint(&mut body).ok()?;
        if !self.playing {
            let packet = configuration::Serverbound::decode(id, body).ok()?;
            self.playing = matches!(packet, configuration::Serverbound::FinishConfiguration(_));
            configure::note(info, &packet);
            return None;
        }
        // Only these are decoded: the rest of play is many and large.
        if id == play::serverbound::ConfigurationAcknowledged::ID {
            (self.playing, self.leaving) = (false, false);
        }
        let wanted = [
            play::serverbound::ChatCommand::ID,
            play::serverbound::CookieResponse::ID,
            play::serverbound::ClientInformation::ID,
        ];
        if !wanted.contains(&id) {
            return None;
        }
        match play::Serverbound::decode(id, body).ok()? {
            play::Serverbound::ClientInformation(c) => {
                client_info::options(info, &c.information);
                None
            }
            play::Serverbound::CookieResponse(c) => Some(Said::Cookie(Box::new(c))),
            play::Serverbound::ChatCommand(c) if level >= LEVEL => {
                let mut words = c.command.as_str().split(' ');
                match (words.next(), words.next(), words.next()) {
                    (Some("instance"), Some(name), None) if !name.is_empty() => {
                        Some(Said::Instance(name.to_owned()))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edge::io::payload_into;
    use crate::protocol::BoundedString;

    fn frame<P: Packet>(packet: &P) -> Vec<u8> {
        let mut out = Vec::new();
        payload_into(&mut out, packet);
        out
    }

    fn command(line: &str) -> Vec<u8> {
        frame(&play::serverbound::ChatCommand {
            command: BoundedString::truncated(line),
        })
    }

    #[test]
    fn only_an_operator_in_play_moves_with_the_command() {
        let (mut watch, mut info) = (Watch::default(), ClientInfo::default());
        let done = frame(&configuration::serverbound::FinishConfiguration);
        assert!(watch.client_sent(&done, 4, &mut info).is_none());
        assert!(watch.in_play());

        for (line, level) in [("instance lobby", 1), ("instance a b", 4), ("list", 4)] {
            assert!(
                watch
                    .client_sent(&command(line), level, &mut info)
                    .is_none()
            );
        }
        let said = watch.client_sent(&command("instance lobby"), 2, &mut info);
        assert!(matches!(said, Some(Said::Instance(name)) if name == "lobby"));

        // Inside a bundle the client takes no move.
        let delimiter = frame(&play::clientbound::BundleDelimiter);
        watch.instance_sent(&delimiter);
        assert!(!watch.movable());
        watch.instance_sent(&delimiter);
        assert!(watch.movable());

        // The instance reconfigures the client: no move until it is back.
        watch.instance_sent(&frame(&play::clientbound::StartConfiguration));
        assert!(!watch.in_play());
        let ack = frame(&play::serverbound::ConfigurationAcknowledged);
        assert!(watch.client_sent(&ack, 4, &mut info).is_none());
        assert!(watch.client_sent(&done, 4, &mut info).is_none());
        assert!(watch.in_play());
    }
}
