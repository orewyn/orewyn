//! `orewyn:world/lightning-strike`: a lightning bolt before it comes down.

use super::decisions::Cancellable;
use super::player::MOVE_FIELDS;
use super::{Event, FieldDef, Raised};
use crate::BlockPos;
use crate::world::orewyn::player::events as pe;

/// What brings a bolt down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightningCause {
    /// A thunderstorm.
    Weather,
    /// A trident with channeling.
    Channeling,
    /// The `summon` command.
    Command,
    /// The bolt that springs a skeleton trap.
    Trap,
}

/// `orewyn:world/lightning-strike`: a bolt is about to come down. A cancel leaves no bolt,
/// and no trap horse or thunder of the same strike.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightningStrike {
    /// The block that the bolt comes down in.
    pub position: BlockPos,
    /// What brings it down.
    pub cause: LightningCause,
}

impl Event for LightningStrike {
    const NAME: &'static str = "orewyn:world/lightning-strike";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::LightningStrike(s) => Some(s),
            _ => None,
        }
    }
}

// The same one `cancel` field as a move.
impl Cancellable for LightningStrike {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}

/// The typed event of a strike.
pub(super) fn lightning(s: &pe::LightningStrike) -> Raised {
    Raised::LightningStrike(LightningStrike {
        position: [s.position.x, s.position.y, s.position.z].into(),
        cause: match s.cause {
            pe::LightningCause::Weather => LightningCause::Weather,
            pe::LightningCause::Channeling => LightningCause::Channeling,
            pe::LightningCause::Command => LightningCause::Command,
            pe::LightningCause::Trap => LightningCause::Trap,
        },
    })
}
