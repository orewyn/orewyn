//! The objectives of the scoreboard.

use super::{DUMMY, NumberFormat, TRIGGER};
use crate::model::Text;

/// The most bytes of an objective's name.
const MAX_OBJECTIVE_NAME: usize = 128;
/// The most bytes of the name of who has a score.
const MAX_HOLDER: usize = 256;
/// Names that start so belong to what `host:display` shows one player.
const RESERVED: &str = "orewyn_";

/// One named set of scores.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Objective {
    /// The line that a client shows above the scores.
    pub title: Text,
    /// Whether the tab list draws the numbers as hearts.
    pub hearts: bool,
    /// What it counts, as vanilla names it. With `trigger`, players set their own scores,
    /// once for each time it is enabled.
    pub criterion: String,
    /// What is shown in place of the numbers.
    pub number_format: Option<NumberFormat>,
    /// Whether the name of a score follows the name of its holder.
    pub auto_update: bool,
}

/// What a plugin states each time it sets an objective; the rest of it stays.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectiveBasics {
    /// See [`Objective::title`].
    pub title: Text,
    /// See [`Objective::hearts`].
    pub hearts: bool,
    /// Whether the criterion is `trigger`.
    pub trigger: bool,
}

impl Objective {
    /// Whether players set their own scores.
    #[must_use]
    pub fn trigger(&self) -> bool {
        self.criterion == TRIGGER
    }

    /// `old`, or a new objective, with what `basics` states.
    pub(super) fn with(old: Option<&Self>, basics: ObjectiveBasics) -> Self {
        let kept = old.map(|o| o.criterion.as_str());
        let criterion = match kept {
            _ if basics.trigger => TRIGGER,
            Some(kept) if kept != TRIGGER => kept,
            _ => DUMMY,
        };
        Self {
            title: basics.title,
            hearts: basics.hearts,
            criterion: criterion.to_owned(),
            number_format: old.and_then(|o| o.number_format.clone()),
            auto_update: old.is_some_and(|o| o.auto_update),
        }
    }
}

/// Checks the name of an objective: one word of at most 128 bytes that is not reserved.
///
/// # Errors
///
/// What is wrong with it.
pub fn objective_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > MAX_OBJECTIVE_NAME || name.contains(char::is_whitespace) {
        return Err(format!(
            "an objective name is one word of at most {MAX_OBJECTIVE_NAME} bytes, not `{name}`"
        ));
    }
    if name.starts_with(RESERVED) {
        return Err(format!(
            "objective names that start `{RESERVED}` are reserved"
        ));
    }
    Ok(())
}

/// Checks the name of who has a score.
///
/// # Errors
///
/// What is wrong with it.
pub fn holder_name(holder: &str) -> Result<(), String> {
    if holder.is_empty() || holder.len() > MAX_HOLDER {
        return Err(format!("a score holder is 1 to {MAX_HOLDER} bytes"));
    }
    Ok(())
}
