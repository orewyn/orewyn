//! The expressions that plugins allow and deny with, each compiled once however many players
//! share it
//! ([ADR-3537](../../../../../docs/adr/ADR-3537-allow-and-deny-by-regular-expression.md)).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use orewyn_contracts::Expression;

/// The compiled expressions that some player has. One that no player has goes with a later
/// new one.
#[derive(Debug, Default)]
pub struct Expressions(Mutex<Kept>);

#[derive(Debug, Default)]
struct Kept {
    by_text: BTreeMap<String, Weak<Expression>>,
    /// The number of entries at which those that no player has are dropped.
    sweep_at: usize,
}

impl Expressions {
    /// The compiled `expression`.
    ///
    /// # Errors
    ///
    /// Why the expression is refused.
    pub(super) fn get(&self, expression: &str) -> Result<Arc<Expression>, String> {
        // Nothing is left half done by a panic, so a poisoned table is whole.
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = kept.by_text.get(expression).and_then(Weak::upgrade) {
            return Ok(found);
        }
        let new = Arc::new(Expression::new(expression)?);
        if kept.by_text.len() >= kept.sweep_at {
            kept.by_text.retain(|_, held| held.strong_count() > 0);
            kept.sweep_at = kept.by_text.len() * 2 + 64;
        }
        let held = Arc::downgrade(&new);
        kept.by_text.insert(expression.to_owned(), held);
        Ok(new)
    }
}
