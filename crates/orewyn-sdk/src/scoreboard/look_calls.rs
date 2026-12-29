//! The calls of `host:scoreboard` about criteria, number formats and display names.

use alloc::string::String;
use alloc::vec::Vec;

use super::calls::{bytes, entry};
use super::{NumberFormat, ObjectiveDetails, ScoreLooks};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::text::Text;
use crate::text::wire::read_text;
use crate::world::host::scoreboard::{read, write};

/// The first byte of each number format.
const BLANK: u8 = 0;
const STYLED: u8 = 1;
const FIXED: u8 = 2;

fn packed(format: Option<&NumberFormat>) -> Vec<u8> {
    let (kind, text) = match format {
        None => return Vec::new(),
        Some(NumberFormat::Blank) => (BLANK, None),
        Some(NumberFormat::Styled(text)) => (STYLED, Some(text)),
        Some(NumberFormat::Fixed(text)) => (FIXED, Some(text)),
    };
    let mut out = alloc::vec![kind];
    out.extend(text.map(Text::to_wire).unwrap_or_default());
    out
}

fn unpacked(format: &[u8]) -> Option<NumberFormat> {
    let (&kind, text) = format.split_first()?;
    match kind {
        BLANK => Some(NumberFormat::Blank),
        STYLED => read_text(text).map(NumberFormat::Styled),
        FIXED => read_text(text).map(NumberFormat::Fixed),
        _ => None,
    }
}

impl Ctx {
    /// Sets what an objective counts, such as `dummy` or `playerKillCount`. The instance
    /// keeps it and counts nothing: a plugin does. `trigger` lets players use it.
    ///
    /// # Errors
    ///
    /// The name or the criterion is not one word of an allowed length.
    pub fn set_objective_criterion(&mut self, name: &str, criterion: &str) -> Result<(), Error> {
        write::set_criterion(name, criterion).map_err(Error::new)
    }

    /// Sets what players see in place of the numbers of an objective. `None` shows the
    /// numbers.
    ///
    /// # Errors
    ///
    /// The name is not allowed, or the format is over 1024 bytes.
    pub fn set_objective_format(
        &mut self,
        name: &str,
        format: Option<&NumberFormat>,
    ) -> Result<(), Error> {
        write::set_objective_format(name, &packed(format)).map_err(Error::new)
    }

    /// Sets whether the display name of a score follows the name of its holder. The
    /// instance keeps it: a plugin that changes a score sets the name.
    ///
    /// # Errors
    ///
    /// The name is not allowed.
    pub fn set_objective_auto_update(&mut self, name: &str, on: bool) -> Result<(), Error> {
        write::set_auto_update(name, on).map_err(Error::new)
    }

    /// Sets the name that players see in place of the holder's. `None` shows the holder's. A
    /// score that is not there starts at 0.
    ///
    /// # Errors
    ///
    /// The holder or the objective's name is not allowed, or the name is over 1024 bytes.
    pub fn set_score_name(
        &mut self,
        holder: &str,
        objective: &str,
        name: Option<&Text>,
    ) -> Result<(), Error> {
        let name = name.map(Text::to_wire).unwrap_or_default();
        write::set_score_name(holder, objective, &name).map_err(Error::new)
    }

    /// Sets what players see in place of one score's number, over the format of the
    /// objective. `None` shows that one. A score that is not there starts at 0.
    ///
    /// # Errors
    ///
    /// See [`Self::set_score_name`].
    pub fn set_score_format(
        &mut self,
        holder: &str,
        objective: &str,
        format: Option<&NumberFormat>,
    ) -> Result<(), Error> {
        write::set_score_format(holder, objective, &packed(format)).map_err(Error::new)
    }

    /// One objective, `None` when there is none.
    ///
    /// # Errors
    ///
    /// The read fails.
    pub fn objective(&self, name: &str) -> Result<Option<ObjectiveDetails>, Error> {
        let packed = read::objective(name).map_err(Error::new)?;
        let mut list = packed.as_slice();
        Ok(details(&mut list))
    }

    /// What the score of a holder for an objective looks like, `None` when there is no
    /// score.
    ///
    /// # Errors
    ///
    /// The read fails.
    pub fn score_looks(&self, holder: &str, objective: &str) -> Result<Option<ScoreLooks>, Error> {
        let packed = read::score_looks(holder, objective).map_err(Error::new)?;
        let mut list = packed.as_slice();
        Ok(looks(&mut list))
    }
}

fn details(list: &mut &[u8]) -> Option<ObjectiveDetails> {
    let title = read_text(bytes(list, 0)?.0)?;
    let (criterion, _): (String, _) = entry(list, 0)?;
    let (format, flags) = bytes(list, 1)?;
    let flags = flags.first().copied().unwrap_or_default();
    Some(ObjectiveDetails {
        title,
        criterion,
        hearts: flags & 1 != 0,
        number_format: unpacked(format),
        auto_update: flags & 2 != 0,
    })
}

fn looks(list: &mut &[u8]) -> Option<ScoreLooks> {
    let name = bytes(list, 0)?.0;
    let format = bytes(list, 0)?.0;
    Some(ScoreLooks {
        name: (!name.is_empty()).then(|| read_text(name)).flatten(),
        number_format: unpacked(format),
    })
}
