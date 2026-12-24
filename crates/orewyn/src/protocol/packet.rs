//! The packet trait and the markers for states and directions.

use crate::protocol::codec::{Decode, Encode};

/// A protocol state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum State {
    /// The first packet of a connection.
    Handshake,
    /// Server list ping.
    Status,
    /// Login and encryption.
    Login,
    /// Registry data and settings, before play.
    Configuration,
    /// In the world.
    Play,
}

impl State {
    /// The lower-case name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Handshake => "handshake",
            Self::Status => "status",
            Self::Login => "login",
            Self::Configuration => "configuration",
            Self::Play => "play",
        }
    }
}

/// Which way a packet travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// From the server to the client.
    Clientbound,
    /// From the client to the server.
    Serverbound,
}

impl Direction {
    /// The lower-case name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Clientbound => "clientbound",
            Self::Serverbound => "serverbound",
        }
    }
}

/// Type-level markers for states and directions, so code can only send a
/// packet in its own state.
pub mod marker {
    macro_rules! markers {
        ($($name:ident),*) => {$(
            #[doc = concat!("The `", stringify!($name), "` marker.")]
            #[derive(Debug, Clone, Copy)]
            pub enum $name {}
        )*};
    }
    markers!(
        Handshake,
        Status,
        Login,
        Configuration,
        Play,
        Clientbound,
        Serverbound
    );
}

/// One packet type of one state and direction.
pub trait Packet: Encode + Decode {
    /// The packet ID in its state and direction.
    const ID: i32;
    /// The vanilla name, such as `minecraft:intention`.
    const NAME: &'static str;
    /// The state.
    const STATE: State;
    /// The direction.
    const DIRECTION: Direction;
    /// The state marker.
    type StateMarker;
    /// The direction marker.
    type DirectionMarker;
}

/// One row of the packet table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketInfo {
    /// The state.
    pub state: State,
    /// The direction.
    pub direction: Direction,
    /// The packet ID.
    pub id: i32,
    /// The vanilla name.
    pub name: &'static str,
}
