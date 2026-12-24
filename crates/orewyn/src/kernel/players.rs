//! The host components of a player.

use crate::model::{ConnectionInfo, PlayerProfile};

/// The profile component: UUID (16 bytes), then the name, zero padded to 16.
pub const PROFILE: &str = "host:player/profile";
/// The connection component: see [`connection_row`].
pub const CONNECTION: &str = "host:player/connection";
/// The world component: the handle of the world that the player is in.
pub const WORLD: &str = "host:player/world";
/// The position component: world handle, x, y, z, yaw and pitch (40 bytes).
pub const POSITION: &str = "host:player/position";
/// Bytes in a profile row.
pub const PROFILE_SIZE: usize = 32;
/// Bytes in a connection row.
pub const CONNECTION_SIZE: usize = 80;
/// Bytes in a position row.
pub const POSITION_SIZE: usize = 40;
/// The longest host name that a connection row keeps.
const HOST_BYTES: usize = 64;

/// The row of `host:player/profile`.
#[must_use]
pub fn profile_row(p: &PlayerProfile) -> [u8; PROFILE_SIZE] {
    let mut row = [0u8; PROFILE_SIZE];
    row[..16].copy_from_slice(p.uuid.as_bytes());
    let name = p.name.as_bytes();
    let n = name.len().min(16);
    row[16..16 + n].copy_from_slice(&name[..n]);
    row
}

/// The row of `host:player/connection`: protocol (i32 LE), port (u16 LE),
/// host length (u8), a pad byte, the tick the player joined (u64 LE), then
/// the host name in 64 bytes, zero padded.
#[must_use]
pub fn connection_row(c: &ConnectionInfo, joined_at: u64) -> [u8; CONNECTION_SIZE] {
    let mut row = [0u8; CONNECTION_SIZE];
    row[0..4].copy_from_slice(&c.protocol.to_le_bytes());
    row[4..6].copy_from_slice(&c.port.to_le_bytes());
    let host = &c.host.as_bytes()[..c.host.len().min(HOST_BYTES)];
    row[6] = u8::try_from(host.len()).unwrap_or(0);
    row[8..16].copy_from_slice(&joined_at.to_le_bytes());
    row[16..16 + host.len()].copy_from_slice(host);
    row
}
