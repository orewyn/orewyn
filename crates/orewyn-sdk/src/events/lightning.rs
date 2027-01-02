//! `orewyn:world/lightning-strike`: a lightning bolt before it comes down.

use super::decisions::{FieldDef, decide_fn};
use super::decl::{CANCEL, TEXT, event, value};
use super::{Decisions, Raised, Value};
use crate::BlockPos;
use crate::world::orewyn::player::events as pe;

/// What brings a bolt down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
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

/// The fields of `orewyn:world/lightning-strike`.
pub const LIGHTNING_FIELDS: &[FieldDef] = &[CANCEL, value("harmless", TEXT)];

event! {
    LightningStrike => "orewyn:world/lightning-strike", LIGHTNING_FIELDS;
}

impl Decisions<LightningStrike> {
    decide_fn!(
        /// Sets whether the bolt is only seen and heard: a harmless one lights no fire and
        /// hurts nothing, but still powers a lightning rod. Without a decision the bolt is
        /// what its cause made it.
        set_harmless, LIGHTNING_FIELDS, "harmless",
        value Set(bool) => |harmless| Value::Int(i64::from(harmless)));
    decide_fn!(
        /// The same at override rank.
        override_harmless, LIGHTNING_FIELDS, "harmless",
        value Override(bool) => |harmless| Value::Int(i64::from(harmless)));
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
