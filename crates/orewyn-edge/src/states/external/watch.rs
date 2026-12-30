//! The few packets that the proxy reads while it carries a player: those that
//! move the client between play and configuration, what the client says about
//! itself, and what moves the player on: a command of an operator, or a
//! message of the instance on the `bungeecord:main` channel.

use super::bungee;
use crate::model::ClientInfo;
use crate::protocol::generated::{configuration, play};
use crate::protocol::{Packet, TextComponent, read_varint};

use crate::edge::io::payload;
use crate::edge::states::{client_info, configuration as configure};

/// The state that the client of a carried player is in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Stage {
    #[default]
    Configuration,
    /// The instance ended configuration, which the client has not
    /// acknowledged yet. It reads play packets already.
    Finishing,
    Play,
    /// The instance sent the client back to configuration, which the client
    /// has not acknowledged yet. It reads configuration packets already.
    Leaving,
}

/// Where the client of a carried player is.
#[derive(Debug, Default)]
pub(super) struct Watch {
    stage: Stage,
    /// The instance is between two bundle delimiters: the client holds the
    /// packets back and takes no `start_configuration` of the proxy's.
    bundling: bool,
}

/// What a side said that is for the proxy, and goes no further.
pub(super) enum Said {
    /// Move to this instance: a `Connect` of the instance.
    Instance(String),
    /// A command line of the client, which may be the proxy's.
    Command(String),
    /// A request of the client for completions, which may be for the proxy's.
    Suggest { id: i32, line: String },
    /// The command tree of the instance, to which the proxy adds its own.
    Tree(Box<play::clientbound::Commands>),
    /// An answer to a cookie request.
    Cookie(Box<play::serverbound::CookieResponse>),
    /// Another message on the proxy's channel. A client's would pass for one
    /// of the proxy's answers, and an instance's means nothing to a client.
    Nothing,
}

impl Watch {
    /// Whether the proxy may take the client out of play now.
    pub(super) const fn in_play(&self) -> bool {
        matches!(self.stage, Stage::Play)
    }

    /// Whether the proxy may move the client now.
    pub(super) const fn movable(&self) -> bool {
        self.in_play() && !self.bundling
    }

    /// The packets that tell the client why its connection ends, in the state
    /// that it reads in now.
    pub(super) fn goodbye(&self, key: &str) -> Vec<Vec<u8>> {
        let reason = TextComponent::translated(key);
        if matches!(self.stage, Stage::Configuration | Stage::Leaving) {
            return vec![payload(&configuration::clientbound::Disconnect { reason })];
        }
        let close = self
            .bundling
            .then(|| payload(&play::clientbound::BundleDelimiter));
        let disconnect = payload(&play::clientbound::Disconnect { reason });
        close.into_iter().chain([disconnect]).collect()
    }

    /// Reads a frame of the instance.
    pub(super) fn instance_sent(&mut self, frame: &[u8]) -> Option<Said> {
        let mut body = frame;
        let id = read_varint(&mut body).ok()?;
        if !self.in_play() {
            if self.stage == Stage::Configuration
                && id == configuration::clientbound::FinishConfiguration::ID
            {
                self.stage = Stage::Finishing;
            }
            return None;
        }
        match id {
            play::clientbound::StartConfiguration::ID => self.stage = Stage::Leaving,
            id @ play::clientbound::Commands::ID => {
                let play::Clientbound::Commands(tree) = play::Clientbound::decode(id, body).ok()?
                else {
                    return None;
                };
                return Some(Said::Tree(Box::new(tree)));
            }
            play::clientbound::BundleDelimiter::ID => self.bundling = !self.bundling,
            id @ play::clientbound::CustomPayload::ID => {
                let play::Clientbound::CustomPayload(p) =
                    play::Clientbound::decode(id, body).ok()?
                else {
                    return None;
                };
                if p.channel.as_str() == bungee::CHANNEL {
                    return Some(bungee::connect(&p.data).map_or(Said::Nothing, Said::Instance));
                }
            }
            _ => {}
        }
        None
    }

    /// Reads a frame of the client, whose settings go into `info`. A packet
    /// that the proxy cannot read is the instance's to judge.
    pub(super) fn client_sent(&mut self, frame: &[u8], info: &mut ClientInfo) -> Option<Said> {
        let mut body = frame;
        let id = read_varint(&mut body).ok()?;
        if matches!(self.stage, Stage::Configuration | Stage::Finishing) {
            let packet = configuration::Serverbound::decode(id, body).ok()?;
            if matches!(packet, configuration::Serverbound::FinishConfiguration(_)) {
                self.stage = Stage::Play;
            }
            if let configuration::Serverbound::CustomPayload(p) = &packet
                && p.channel.as_str() == bungee::CHANNEL
            {
                return Some(Said::Nothing);
            }
            configure::note(info, &packet);
            return None;
        }
        // Only these are decoded: the rest of play is many and large.
        if id == play::serverbound::ConfigurationAcknowledged::ID {
            self.stage = Stage::Configuration;
        }
        let wanted = [
            play::serverbound::ChatCommand::ID,
            play::serverbound::CommandSuggestion::ID,
            play::serverbound::CookieResponse::ID,
            play::serverbound::ClientInformation::ID,
            play::serverbound::CustomPayload::ID,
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
            play::Serverbound::CustomPayload(p) if p.channel.as_str() == bungee::CHANNEL => {
                Some(Said::Nothing)
            }
            play::Serverbound::ChatCommand(c) => Some(Said::Command(c.command.as_str().to_owned())),
            play::Serverbound::CommandSuggestion(c) => Some(Said::Suggest {
                id: c.id.0,
                line: c.command.as_str().to_owned(),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
