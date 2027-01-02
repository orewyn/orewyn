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
