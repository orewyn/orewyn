//! The calls of `host:scoreboard`.

use alloc::string::String;
use alloc::vec::Vec;

use super::{DisplaySlot, Objective, ObjectiveInfo, Score};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::scoreboard::{read, write};

/// Takes one text and then `rest` bytes off a packed list.
pub(super) fn entry<'a>(list: &mut &'a [u8], rest: usize) -> Option<(String, &'a [u8])> {
    let (text, fixed) = bytes(list, rest)?;
    Some((String::from_utf8_lossy(text).into_owned(), fixed))
}

/// Takes one entry's bytes and then `rest` bytes off a packed list.
pub(super) fn bytes<'a>(list: &mut &'a [u8], rest: usize) -> Option<(&'a [u8], &'a [u8])> {
    let (length, after) = list.split_first_chunk::<4>()?;
    let (text, after) = after.split_at_checked(u32::from_le_bytes(*length) as usize)?;
    let (fixed, after) = after.split_at_checked(rest)?;
    *list = after;
    Some((text, fixed))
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
        Ok(core::iter::from_fn(|| {
            let (name, _) = entry(&mut list, 0)?;
            let (title, flags) = entry(&mut list, 1)?;
            let flags = flags.first().copied().unwrap_or_default();
            Some(ObjectiveInfo {
                name,
                title,
                hearts: flags & 1 != 0,
                trigger: flags & 2 != 0,
            })
        })
        .collect())
    }

    /// Sets the score of a holder, which is a player's name or the UUID of an entity.
    /// The selector option `scores` reads it.
    ///
    /// # Errors
    ///
    /// The holder or the objective's name is not allowed.
    pub fn set_score(&mut self, holder: &str, objective: &str, value: i32) -> Result<(), Error> {
        write::set_score(holder, objective, value, false).map_err(Error::new)
    }

    /// Adds to the score of a holder. A score that is not there counts as 0.
    ///
    /// # Errors
    ///
    /// See [`Self::set_score`].
    pub fn add_score(&mut self, holder: &str, objective: &str, value: i32) -> Result<(), Error> {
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
        let scores = core::iter::from_fn(|| entry(&mut list, 4));
        Ok(scores
            .map(|(holder, value)| (holder, number(value)))
            .collect())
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
    pub fn set_score_display(&mut self, slot: &DisplaySlot, objective: &str) -> Result<(), Error> {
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
