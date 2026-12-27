//! `orewyn:player/resource-pack`.

use alloc::string::String;

use super::{Event, Raised};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// What a client says happened to a resource pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackState {
    /// The pack is in use.
    Loaded,
    /// The player said no.
    Declined,
    /// The download failed, also when the hash does not match.
    FailedDownload,
    /// The player said yes.
    Accepted,
    /// The download is done.
    Downloaded,
    /// The client does not take the URL.
    InvalidUrl,
    /// The client could not load the pack.
    FailedReload,
    /// The client dropped the pack, as after `ctx.remove_resource_pack`. When a plugin offers a
    /// number again, the client can report this for the pack that the new one replaces.
    Discarded,
}

/// `orewyn:player/resource-pack`: the client's word on a pack that
/// `ctx.send_resource_pack` offered. React to it. The client can say what it
/// likes, so do not rely on it for more than what the player sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerResourcePack {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that sent the pack: compare it with your own.
    pub plugin: String,
    /// The plugin's number for the pack.
    pub pack: u8,
    /// What happened.
    pub state: PackState,
}

impl Event for PlayerResourcePack {
    const NAME: &'static str = "orewyn:player/resource-pack";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerResourcePack(p) => Some(p),
            _ => None,
        }
    }
}

/// The typed event of the bindings.
pub(super) fn raised(player: PlayerHandle, seq: u64, a: pe::ResourcePack) -> Raised {
    Raised::PlayerResourcePack(PlayerResourcePack {
        player,
        seq,
        plugin: a.plugin,
        pack: a.pack,
        state: match a.state {
            pe::PackState::Loaded => PackState::Loaded,
            pe::PackState::Declined => PackState::Declined,
            pe::PackState::FailedDownload => PackState::FailedDownload,
            pe::PackState::Accepted => PackState::Accepted,
            pe::PackState::Downloaded => PackState::Downloaded,
            pe::PackState::InvalidUrl => PackState::InvalidUrl,
            pe::PackState::FailedReload => PackState::FailedReload,
            pe::PackState::Discarded => PackState::Discarded,
        },
    })
}
