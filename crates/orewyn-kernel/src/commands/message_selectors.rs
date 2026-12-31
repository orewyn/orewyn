//! The selectors in a `message` argument, replaced by the names that they mean.

use crate::model::command::{ArgKind, selector_at};

use super::Source;
use crate::kernel::tick::State;
use crate::kernel::worlds::permissions::operator::SELECTOR;

impl State {
    /// `text` with each selector replaced, as vanilla's `MessageArgument` does for a
    /// sender who may use selectors.
    ///
    /// # Errors
    ///
    /// A selector that is wrong.
    pub(super) fn message(&self, by: &Source, text: &str) -> Result<String, String> {
        if !self.source_may(by, SELECTOR) {
            return Ok(text.to_owned());
        }
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find('@') {
            let (before, found) = rest.split_at_checked(at).unwrap_or((rest, ""));
            out.push_str(before);
            let Some(len) = selector_at(found) else {
                out.push('@');
                rest = found.get(1..).unwrap_or_default();
                continue;
            };
            let word = found.get(..len).unwrap_or(found);
            let meant = self.find(by, &ArgKind::Entities, word)?;
            let names: Vec<String> = meant.into_iter().map(|e| self.entity_name(e)).collect();
            out.push_str(&names.join(", "));
            rest = found.get(len..).unwrap_or_default();
        }
        out.push_str(rest);
        Ok(out)
    }
}
