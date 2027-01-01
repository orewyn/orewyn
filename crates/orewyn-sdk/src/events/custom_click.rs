//! `orewyn:player/custom-click`.

use super::decl::{REFUSE_FIELDS, event};
use alloc::string::String;

use super::Raised;
use crate::BlockPos;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

pub(super) fn raised(player: PlayerHandle, seq: u64, a: pe::CustomClick) -> Raised {
    Raised::PlayerCustomClick(PlayerCustomClick {
        player,
        seq,
        id: a.id,
        payload: a.payload,
        sign: a.sign.map(|b| [b.x, b.y, b.z]).map(Into::into),
    })
}

/// `orewyn:player/custom-click`: a `custom` click event of a sign, or of a dialog or a
/// text that no plugin made with the SDK. React to it, and only to your own IDs. For a
/// click in the client, the client says the ID and the payload, so trust neither. A
/// moderator can cancel it: then you do not hear it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerCustomClick {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The `namespace:path`.
    pub id: String,
    /// What it carries, as SNBT.
    pub payload: Option<String>,
    /// The sign that the player clicked. `None` for a click in the client.
    pub sign: Option<BlockPos>,
}

event! {
    PlayerCustomClick => "orewyn:player/custom-click", REFUSE_FIELDS;
}
