//! What the scoreboard says of its holders.

use std::collections::{BTreeMap, BTreeSet};

use super::Scoreboard;
use crate::model::selector::Range;

impl Scoreboard {
    /// Every holder of a score, sorted by name.
    #[must_use]
    pub fn holders(&self) -> Vec<String> {
        let all = self.scores.values().flat_map(BTreeMap::keys);
        all.collect::<BTreeSet<_>>().into_iter().cloned().collect()
    }

    /// Whether a holder has a score in every range of a selector's `scores=`.
    #[must_use]
    pub fn matches(&self, holder: &str, ranges: &[(String, Range)]) -> bool {
        ranges.iter().all(|(objective, range)| {
            self.score(holder, objective)
                .is_some_and(|s| range.holds(f64::from(s.value)))
        })
    }
}
