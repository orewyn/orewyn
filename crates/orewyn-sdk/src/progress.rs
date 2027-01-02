//! A player's advancements, statistics, toasts and recipe book. Needs `host:progress/read` to read and
//! `host:progress/write` to change. Changes apply after the plugin calls of the tick.
//!
//! [`orewyn:advancement/done`](crate::events::AdvancementDone),
//! [`orewyn:advancement/revoke`](crate::events::AdvancementRevoke) and
//! [`orewyn:statistic/change`](crate::events::StatisticChange) tell of changes.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn reward(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     if !ctx.advancement(player, "minecraft:story/root")?.done {
//!         ctx.grant_advancement(player, "minecraft:story/root")?;
//!     }
//!     ctx.add_statistic(player, StatKind::Custom, "minecraft:jump", 1)?;
//!     ctx.show_toast(player, "minecraft:diamond", "Well done", Frame::Goal)
//! }
//! # let _ = reward;
//! ```

use alloc::string::String;

use crate::handles::PlayerHandle;

use alloc::vec::Vec;

/// What a statistic counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StatKind {
    /// Blocks mined.
    Mined,
    /// Items crafted.
    Crafted,
    /// Items used.
    Used,
    /// Items broken.
    Broken,
    /// Items picked up.
    PickedUp,
    /// Items dropped.
    Dropped,
    /// Mobs killed.
    Killed,
    /// Deaths by a mob.
    KilledBy,
    /// Vanilla's named counters, such as `minecraft:jump`.
    Custom,
}

impl StatKind {
    /// In the order of the host's numbers.
    const ALL: [Self; 9] = [
        Self::Mined,
        Self::Crafted,
        Self::Used,
        Self::Broken,
        Self::PickedUp,
        Self::Dropped,
        Self::Killed,
        Self::KilledBy,
        Self::Custom,
    ];

    pub(crate) fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// The host's name of the kind.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mined => "mined",
            Self::Crafted => "crafted",
            Self::Used => "used",
            Self::Broken => "broken",
            Self::PickedUp => "picked_up",
            Self::Dropped => "dropped",
            Self::Killed => "killed",
            Self::KilledBy => "killed_by",
            Self::Custom => "custom",
        }
    }
}

/// One change of [`Ctx::add_statistics`](crate::Ctx::add_statistics): what
/// [`Ctx::add_statistic`](crate::Ctx::add_statistic) takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatisticAdd<'a> {
    /// Whose counter.
    pub player: PlayerHandle,
    /// What it counts.
    pub kind: StatKind,
    /// The counter, such as `minecraft:jump`.
    pub key: &'a str,
    /// How much to add, which may be negative.
    pub amount: i32,
}

/// `changes` as the host reads them. A key is cut at 65535 bytes, and the host knows none
/// that long.
#[cfg(orewyn_worlds)]
fn pack_changes(changes: &[StatisticAdd<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    for change in changes {
        let key = change.key.as_bytes();
        let length = u16::try_from(key.len()).unwrap_or(u16::MAX);
        out.extend_from_slice(&change.player.to_bytes());
        out.push(change.kind as u8);
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&key[..usize::from(length)]);
        out.extend_from_slice(&change.amount.to_le_bytes());
    }
    out
}

/// The frame of a toast, which picks its first line and sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Frame {
    /// "Advancement Made!"
    #[default]
    Task,
    /// "Goal Reached!"
    Goal,
    /// "Challenge Complete!"
    Challenge,
}

/// How far a player is with an advancement.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Advancement {
    /// Whether it is completed.
    pub done: bool,
    /// The criteria by name, each with when it was obtained in milliseconds since the Unix
    /// epoch.
    pub criteria: Vec<(String, Option<i64>)>,
}

/// Reads the lines that the host answers with.
#[cfg(any(orewyn_worlds, test))]
fn advancement_of(text: &str) -> Advancement {
    let mut advancement = Advancement::default();
    for (name, value) in text.lines().filter_map(|line| line.rsplit_once('=')) {
        // The first line is `done`; a criterion may have that name too.
        if name == "done" && advancement.criteria.is_empty() && value.parse::<bool>().is_ok() {
            advancement.done = value == "true";
        } else {
            advancement.criteria.push((name.into(), value.parse().ok()));
        }
    }
    advancement
}

#[cfg(orewyn_worlds)]
mod calls;
#[cfg(orewyn_worlds)]
mod told;
#[cfg(orewyn_worlds)]
mod triggers;
