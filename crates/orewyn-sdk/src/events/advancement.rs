//! The events of advancements.

use alloc::string::String;

use super::{Event, Raised};
use crate::handles::PlayerHandle;

/// `orewyn:advancement/load`: advancements can be added, in the first tick and after
/// each reload. Instance-scope plugins get it; react to it with
/// `#[orewyn::react("orewyn:advancement/load")]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdvancementLoad;

impl Event for AdvancementLoad {
    const NAME: &'static str = "orewyn:advancement/load";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::AdvancementLoad(e) => Some(e),
            _ => None,
        }
    }
}

/// `orewyn:advancement/reward`: a player completed an advancement whose rewards name a
/// function, which may be another plugin's. React to it with
/// `#[orewyn::react("orewyn:advancement/reward")]` and check the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvancementReward {
    /// Who completed it.
    pub player: PlayerHandle,
    /// The function, such as `test:prize`.
    pub function: String,
}

impl AdvancementReward {
    /// Reads the payload: the player's slot and generation, then the function.
    pub(crate) fn from_payload(payload: &[u8]) -> Option<Self> {
        let (slot, rest) = payload.split_first_chunk::<4>()?;
        let (generation, function) = rest.split_first_chunk::<4>()?;
        Some(Self {
            player: PlayerHandle::new(u32::from_le_bytes(*slot), u32::from_le_bytes(*generation)),
            function: String::from_utf8(function.to_vec()).ok()?,
        })
    }
}

impl Event for AdvancementReward {
    const NAME: &'static str = "orewyn:advancement/reward";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::AdvancementReward(e) => Some(e),
            _ => None,
        }
    }
}
