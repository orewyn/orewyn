//! Who a player is and how they connected.

use std::net::IpAddr;

use uuid::Uuid;

/// A player after login.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlayerProfile {
    /// The player's UUID.
    pub uuid: Uuid,
    /// The player's name, at most 16 characters.
    pub name: String,
}

/// How a client connected: what the handshake said and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ConnectionInfo {
    /// The protocol version from the handshake.
    pub protocol: i32,
    /// The host name that the client typed.
    pub host: String,
    /// The port that the client typed.
    pub port: u16,
    /// The address of the client.
    pub remote_ip: IpAddr,
    /// What the client said about itself in configuration.
    #[serde(default)]
    pub client: crate::model::client_info::ClientInfo,
    /// The operator level from `ops.json`; 0 for a player who is not an operator.
    #[serde(default)]
    pub operator: u8,
}
