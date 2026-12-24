//! What moves a player to another instance: the cookie it takes along and
//! the transfer itself.

/// The longest cookie a client keeps.
pub const MAX_COOKIE: usize = 5_120;

/// One of the two things the instance sends a client for a transfer.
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
}
