//! The progress of one advancement, as the screen takes it.

use std::fmt;

/// The criteria of one advancement, with when each was obtained in milliseconds since the
/// Unix epoch.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AdvancementCriteria {
    /// `namespace:path`.
    pub id: String,
    /// The criteria by name.
    pub criteria: Vec<(String, Option<i64>)>,
}

// A replay compares outputs by this text, and the times come from the clock.
impl fmt::Debug for AdvancementCriteria {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let criteria = self.criteria.iter();
        let criteria: Vec<_> = criteria.map(|(name, at)| (name, at.is_some())).collect();
        f.debug_struct("AdvancementCriteria")
            .field("id", &self.id)
            .field("criteria", &criteria)
            .finish()
    }
}
