//! `orewyn:player/custom-click`.

use alloc::string::String;

use super::{Event, Raised};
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
/// click in the client, the client says the ID and the payload, so trust neither.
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

impl Event for PlayerCustomClick {
    const NAME: &'static str = "orewyn:player/custom-click";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerCustomClick(p) => Some(p),
            _ => None,
        }
    }
}
