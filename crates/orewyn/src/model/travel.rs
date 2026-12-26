//! What moves a player to another instance: the cookie it takes along and
//! the transfer itself, or behind a proxy the switch that keeps the connection.

/// The longest cookie a client keeps.
pub const MAX_COOKIE: usize = 5_120;

/// One thing the instance asks the edge to do to move a player.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Travel {
    /// The client keeps `data` under `key` until it leaves the game.
    StoreCookie {
        /// `namespace:path`.
        key: String,
        /// At most [`MAX_COOKIE`] bytes.
        data: Vec<u8>,
    },
    /// The client leaves and joins the instance at this address.
    Transfer {
        /// A host name or an address.
        host: String,
        /// The port.
        port: u16,
    },
    /// The proxy moves the player to this game instance of its cluster, on the
    /// connection that the client has
    /// ([ADR-0294](../../docs/adr/ADR-0294-switching-instances.md)).
    Switch {
        /// The name in the proxy's `cluster.games`.
        instance: String,
    },
}
