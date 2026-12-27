//! The scoreboard of the instance: objectives, scores, triggers and display slots that
//! every player, every selector and every plugin share (`host:scoreboard`). Reading needs
//! `host:scoreboard/read`, and you can call it in decide. Changing needs
//! `host:scoreboard/write`.
//!
//! A change applies after this tick's calls, in the order asked, and a read in the same call
//! does not see it. A change that cannot apply, such as for an objective that is not there,
//! is logged and dropped. The sidebar that [`board`](crate::display::board) shows one player
//! takes the place of the shared one for that player.
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::scoreboard::{DisplaySlot, Objective};
//!
//! fn kills(ctx: &mut Ctx, player: &str) -> Result<(), Error> {
//!     ctx.set_objective("kills", &Objective::new("Kills"))?;
//!     ctx.set_score_display(&DisplaySlot::Sidebar, "kills")?;
//!     ctx.add_score(player, "kills", 1)
//! }
//! # let _ = kills;
//! ```

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;

use crate::text::Text;

/// How an objective looks and who changes its scores.
#[derive(Debug, Clone)]
pub struct Objective {
    /// The line that a player sees above the scores.
    pub title: Text,
    /// Whether the tab list draws the numbers as hearts.
    pub hearts: bool,
    /// Whether it is a trigger: a player changes the score once for each time you enable it.
    pub trigger: bool,
}

impl Objective {
    /// An objective with numbers that is not a trigger.
    #[must_use]
    pub fn new(title: impl Into<Text>) -> Self {
        Self {
            title: title.into(),
            hearts: false,
            trigger: false,
        }
    }

    /// Draws the numbers in the tab list as hearts.
    #[must_use]
    pub fn hearts(mut self) -> Self {
        self.hearts = true;
        self
    }

    /// Makes it a trigger.
    #[must_use]
    pub fn trigger(mut self) -> Self {
        self.trigger = true;
        self
    }
}

/// An objective as [`Ctx::objectives`](crate::ctx::Ctx::objectives) lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectiveInfo {
    /// Its name.
    pub name: String,
    /// Its title without colors.
    pub title: String,
    /// Whether the tab list draws the numbers as hearts.
    pub hearts: bool,
    /// Whether it is a trigger.
    pub trigger: bool,
}

/// One score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    /// The number.
    pub value: i32,
    /// Whether the holder can use the trigger.
    pub enabled: bool,
}

/// Where players see an objective.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DisplaySlot {
    /// Beside the names in the tab list.
    List,
    /// At the side of the screen.
    Sidebar,
    /// Under the name tags.
    BelowName,
    /// The sidebar of the players in a team of a color such as `red` or `dark_blue`.
    TeamSidebar(String),
}

impl DisplaySlot {
    /// The name that vanilla gives the slot.
    #[must_use]
    pub fn name(&self) -> Cow<'static, str> {
        match self {
            Self::List => "list".into(),
            Self::Sidebar => "sidebar".into(),
            Self::BelowName => "below_name".into(),
            Self::TeamSidebar(color) => format!("sidebar.team.{color}").into(),
        }
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::{DisplaySlot, Objective, ObjectiveInfo, Score};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::scoreboard::{read, write};

    /// Takes one text and then `rest` bytes off a packed list.
    fn entry<'a>(list: &mut &'a [u8], rest: usize) -> Option<(String, &'a [u8])> {
        let (length, after) = list.split_first_chunk::<4>()?;
        let (text, after) = after.split_at_checked(u32::from_le_bytes(*length) as usize)?;
        let (fixed, after) = after.split_at_checked(rest)?;
        *list = after;
        Some((String::from_utf8_lossy(text).into_owned(), fixed))
    }

    fn number(bytes: &[u8]) -> i32 {
        bytes.first_chunk().map_or(0, |b| i32::from_le_bytes(*b))
    }

    impl Ctx {
        /// Adds an objective, or changes it and keeps its scores. A name is one word of at
        /// most 128 bytes that does not start `orewyn_`. The instance holds at most 256.
        ///
        /// # Errors
        ///
        /// The name is not allowed.
        pub fn set_objective(&mut self, name: &str, objective: &Objective) -> Result<(), Error> {
            let title = objective.title.to_wire();
            let (hearts, trigger) = (objective.hearts, objective.trigger);
            write::set_objective(name, &title, hearts, trigger).map_err(Error::new)
        }

        /// Removes an objective with its scores.
        ///
        /// # Errors
        ///
        /// The name is not allowed.
        pub fn remove_objective(&mut self, name: &str) -> Result<(), Error> {
            write::remove_objective(name).map_err(Error::new)
        }

        /// The objectives of the instance, sorted by name.
        ///
        /// # Errors
        ///
        /// The read fails.
        pub fn objectives(&self) -> Result<Vec<ObjectiveInfo>, Error> {
            let packed = read::objectives().map_err(Error::new)?;
            let mut list = packed.as_slice();
            let mut objectives = Vec::new();
            while let Some((name, _)) = entry(&mut list, 0) {
                let Some((title, flags)) = entry(&mut list, 1) else {
                    break;
                };
                let flags = flags.first().copied().unwrap_or_default();
                objectives.push(ObjectiveInfo {
                    name,
                    title,
                    hearts: flags & 1 != 0,
                    trigger: flags & 2 != 0,
                });
            }
            Ok(objectives)
        }

        /// Sets the score of a holder, which is a player's name or the UUID of an entity.
        /// The selector option `scores` reads it.
        ///
        /// # Errors
        ///
        /// The holder or the objective's name is not allowed.
        pub fn set_score(
            &mut self,
            holder: &str,
            objective: &str,
            value: i32,
        ) -> Result<(), Error> {
            write::set_score(holder, objective, value, false).map_err(Error::new)
        }

        /// Adds to the score of a holder. A score that is not there counts as 0.
        ///
        /// # Errors
        ///
        /// See [`Self::set_score`].
        pub fn add_score(
            &mut self,
            holder: &str,
            objective: &str,
            value: i32,
        ) -> Result<(), Error> {
            write::set_score(holder, objective, value, true).map_err(Error::new)
        }

        /// Removes the score of a holder for an objective.
        ///
        /// # Errors
        ///
        /// See [`Self::set_score`].
        pub fn remove_score(&mut self, holder: &str, objective: &str) -> Result<(), Error> {
            write::remove_score(holder, objective).map_err(Error::new)
        }

        /// Removes every score of a holder.
        ///
        /// # Errors
        ///
        /// The holder is not allowed.
        pub fn remove_scores(&mut self, holder: &str) -> Result<(), Error> {
            write::remove_score(holder, "").map_err(Error::new)
        }

        /// The score of a holder for an objective, `None` when there is none.
        ///
        /// # Errors
        ///
        /// The read fails.
        pub fn score(&self, holder: &str, objective: &str) -> Result<Option<Score>, Error> {
            let bytes = read::score(holder, objective).map_err(Error::new)?;
            Ok(bytes.split_first_chunk().map(|(value, enabled)| Score {
                value: i32::from_le_bytes(*value),
                enabled: enabled.first() == Some(&1),
            }))
        }

        /// The holders of an objective with their numbers, sorted by holder.
        ///
        /// # Errors
        ///
        /// The read fails.
        pub fn scores(&self, objective: &str) -> Result<Vec<(String, i32)>, Error> {
            let packed = read::scores(objective).map_err(Error::new)?;
            let mut list = packed.as_slice();
            let mut scores = Vec::new();
            while let Some((holder, value)) = entry(&mut list, 4) {
                scores.push((holder, number(value)));
            }
            Ok(scores)
        }

        /// Lets a holder use a trigger objective once, or takes that away.
        ///
        /// # Errors
        ///
        /// See [`Self::set_score`].
        pub fn set_trigger(
            &mut self,
            holder: &str,
            objective: &str,
            enabled: bool,
        ) -> Result<(), Error> {
            write::set_trigger(holder, objective, enabled).map_err(Error::new)
        }

        /// Uses an enabled trigger: sets the score and disables it. Nothing changes when it
        /// is not enabled, so two uses in one tick count once.
        ///
        /// # Errors
        ///
        /// See [`Self::set_score`].
        pub fn take_trigger_set(
            &mut self,
            holder: &str,
            objective: &str,
            value: i32,
        ) -> Result<(), Error> {
            write::take_trigger(holder, objective, value, false).map_err(Error::new)
        }

        /// Uses an enabled trigger as [`Self::take_trigger_set`] does, and adds to the score.
        ///
        /// # Errors
        ///
        /// See [`Self::set_score`].
        pub fn take_trigger_add(
            &mut self,
            holder: &str,
            objective: &str,
            value: i32,
        ) -> Result<(), Error> {
            write::take_trigger(holder, objective, value, true).map_err(Error::new)
        }

        /// Shows an objective in a slot to every player.
        ///
        /// # Errors
        ///
        /// The slot or the objective's name is not allowed.
        pub fn set_score_display(
            &mut self,
            slot: &DisplaySlot,
            objective: &str,
        ) -> Result<(), Error> {
            write::set_display(&slot.name(), objective).map_err(Error::new)
        }

        /// Empties a slot.
        ///
        /// # Errors
        ///
        /// The slot is not allowed.
        pub fn clear_score_display(&mut self, slot: &DisplaySlot) -> Result<(), Error> {
            write::set_display(&slot.name(), "").map_err(Error::new)
        }

        /// The objective that a slot shows.
        ///
        /// # Errors
        ///
        /// The slot is not allowed.
        pub fn score_display(&self, slot: &DisplaySlot) -> Result<Option<String>, Error> {
            let name = read::display(&slot.name()).map_err(Error::new)?;
            Ok(Some(name).filter(|n| !n.is_empty()))
        }
    }
}
