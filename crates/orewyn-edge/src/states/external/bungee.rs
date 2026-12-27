//! The `bungeecord:main` plugin channel, on which a plugin of an external
//! instance asks its proxy to move a player, as lobby plugins do
//! ([ADR-0484](../../../../../../docs/adr/ADR-0484-moves-on-the-bungeecord-channel.md)).

use crate::protocol::generated::configuration::serverbound::CustomPayload;
use crate::protocol::{Identifier, RestBytes};

/// The name of the channel.
pub(super) const CHANNEL: &str = "bungeecord:main";

/// Tells an instance that the proxy listens on the channel. A Paper server
/// drops a plugin's message on a channel that was never registered.
pub(super) fn register() -> Option<CustomPayload> {
    Some(CustomPayload {
        channel: Identifier::minecraft("register").ok()?,
        data: RestBytes::new(CHANNEL.as_bytes().to_vec()).ok()?,
    })
}

/// The instance that a message on the channel moves the player to: a
/// `Connect` with its name, both written as Java's `writeUTF` does.
pub(super) fn connect(mut data: &[u8]) -> Option<String> {
    if text(&mut data)? != "Connect" {
        return None;
    }
    text(&mut data).map(str::to_owned)
}

/// Takes a string that Java's `writeUTF` wrote.
// ponytail: UTF-8 is Java's modified form for every name without a NUL or an
// emoji; `wire` has the full reader, which `protocol` can export if one needs it.
fn text<'a>(data: &mut &'a [u8]) -> Option<&'a str> {
    let (length, rest) = data.split_first_chunk::<2>()?;
    let (text, rest) = rest.split_at_checked(u16::from_be_bytes(*length).into())?;
    *data = rest;
    std::str::from_utf8(text).ok()
}
