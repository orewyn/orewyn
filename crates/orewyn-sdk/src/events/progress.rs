//! The events of a player's advancements and statistics.

use alloc::string::String;
use alloc::string::ToString;

use super::decisions::{Cancellable, FieldDef};
use super::player::MOVE_FIELDS;
use super::{Event, Raised};
use crate::handles::PlayerHandle;
use crate::progress::StatKind;

/// The player handle that each payload starts with, and the rest.
pub(super) fn player(payload: &[u8]) -> Option<(PlayerHandle, &[u8])> {
    let (slot, rest) = payload.split_first_chunk::<4>()?;
    let (generation, rest) = rest.split_first_chunk::<4>()?;
    let handle = PlayerHandle::new(u32::from_le_bytes(*slot), u32::from_le_bytes(*generation));
    Some((handle, rest))
}

fn text(bytes: &[u8]) -> Option<String> {
    core::str::from_utf8(bytes).ok().map(ToString::to_string)
}

/// `orewyn:advancement/done`: a player completed an advancement, recipes included. A cancel stops
/// the chat message. The player gets the rewards all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvancementDone {
    /// Who completed it.
    pub player: PlayerHandle,
    /// The advancement, such as `minecraft:story/root`.
    pub advancement: String,
}

impl AdvancementDone {
    pub(crate) fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        // The host's ticket of the message comes first.
        let (_, id) = rest.split_first_chunk::<4>()?;
        Some(Self {
            player,
            advancement: text(id)?,
        })
    }
}

impl Cancellable for AdvancementDone {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}

/// `orewyn:advancement/revoke`: a plugin revoked an advancement, or a criterion of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvancementRevoke {
    /// Who lost it.
    pub player: PlayerHandle,
    /// The advancement.
    pub advancement: String,
}

impl AdvancementRevoke {
    pub(crate) fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, id) = player(payload)?;
        Some(Self {
            player,
            advancement: text(id)?,
        })
    }
}

/// `orewyn:statistic/change`: a statistic changed. Distances and counters of time change
/// all the time and raise nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatisticChange {
    /// Whose.
    pub player: PlayerHandle,
    /// What it counts.
    pub kind: StatKind,
    /// Its key, such as `minecraft:jump`.
    pub key: String,
    /// The value after the change.
    pub value: i32,
    /// What was added.
    pub amount: i32,
}

impl StatisticChange {
    pub(crate) fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = player(payload)?;
        let (kind, rest) = rest.split_first()?;
        let (value, rest) = rest.split_first_chunk::<4>()?;
        let (amount, key) = rest.split_first_chunk::<4>()?;
        Some(Self {
            player,
            kind: StatKind::from_index(*kind)?,
            key: text(key)?,
            value: i32::from_le_bytes(*value),
            amount: i32::from_le_bytes(*amount),
        })
    }
}

macro_rules! events {
    ($($event:ident => $name:literal,)*) => {$(
        impl Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &Raised) -> Option<&Self> {
                match raised {
                    Raised::$event(e) => Some(e),
                    _ => None,
                }
            }
        }
    )*};
}

events!(
    AdvancementDone => "orewyn:advancement/done",
    AdvancementRevoke => "orewyn:advancement/revoke",
    StatisticChange => "orewyn:statistic/change",
);
