//! What an objective and a score look like beyond their numbers
//! ([ADR-2574](../../../../docs/adr/ADR-2574-the-scoreboard-keeps-what-it-does-not-act-on.md)).

use crate::model::Text;
use crate::wire::{Nbt, NbtCompound};

/// The criterion of an objective that only commands and plugins change.
pub const DUMMY: &str = "dummy";
/// The criterion of an objective that players use.
pub const TRIGGER: &str = "trigger";
/// The most bytes of a criterion.
const MAX_CRITERION: usize = 256;

/// What a client shows in place of a score's number.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum NumberFormat {
    /// Nothing.
    Blank,
    /// The number, in the colour and styles of the first span.
    Styled(Text),
    /// This text.
    Fixed(Text),
}

impl NumberFormat {
    /// The format that draws the number in the style of `text`, whose words are dropped.
    #[must_use]
    pub fn styled(mut text: Text) -> Self {
        text.spans.truncate(1);
        if let Some(span) = text.spans.first_mut() {
            span.text.clear();
            if let Some(extra) = &mut span.extra {
                extra.content = crate::model::Content::Literal;
            }
        }
        Self::Styled(text)
    }

    /// The style of a [`Self::Styled`] format as a component's keys.
    #[must_use]
    pub fn style(text: &Text) -> NbtCompound {
        let component = text.to_component(&|_| None);
        let Ok(Nbt::Compound(mut style)) = component else {
            return NbtCompound::new();
        };
        style.remove("text");
        style
    }
}

/// What one score looks like.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ScoreLooks {
    /// The name shown in place of the holder's.
    pub name: Option<Text>,
    /// What is shown in place of the number, over the objective's format.
    pub number_format: Option<NumberFormat>,
}

/// One change of what a score looks like.
#[derive(Debug, Clone, PartialEq)]
pub enum ScoreLook {
    /// The name shown in place of the holder's.
    Name(Option<Text>),
    /// What is shown in place of the number.
    NumberFormat(Option<NumberFormat>),
}

/// One change of an objective that keeps the rest of it.
#[derive(Debug, Clone, PartialEq)]
pub enum ObjectiveOption {
    /// What the objective counts. Orewyn keeps it and counts nothing.
    Criterion(String),
    /// What is shown in place of the numbers.
    NumberFormat(Option<NumberFormat>),
    /// Whether the name of a score follows the name of its holder. Orewyn keeps it and
    /// whoever changes a score acts on it.
    AutoUpdate(bool),
}

/// Checks a criterion: one word of at most 256 bytes.
///
/// # Errors
///
/// What is wrong with it.
pub fn criterion_name(criterion: &str) -> Result<(), String> {
    let spaced = criterion.contains(char::is_whitespace);
    if criterion.is_empty() || criterion.len() > MAX_CRITERION || spaced {
        return Err(format!(
            "a criterion is one word of at most {MAX_CRITERION} bytes, not `{criterion}`"
        ));
    }
    Ok(())
}
