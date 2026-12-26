//! The observation log: what a player or another plugin can observe, in a
//! stable order ([ADR-0072](../../../docs/adr/ADR-0072-the-observation-log.md)).

use std::fmt;

/// One thing that a player saw. Internal state, the order of calls inside
/// a step and timing are not observations.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Observation {
    /// The scenario step in which it was seen.
    pub step: u64,
    /// Who saw it: a player name, or `server` for the server list.
    pub subject: String,
    /// `message`, `respawn`, `disconnected` or `status`.
    pub kind: String,
    /// What was seen, as text.
    pub value: String,
}

impl fmt::Display for Observation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "step {}: {} saw {} {:?}",
            self.step, self.subject, self.kind, self.value
        )
    }
}

/// Observations sorted by step, subject, kind and value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ObservationLog(Vec<Observation>);

/// The first place where two logs differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// The observation of the left log, or `None` when it has fewer.
    pub left: Option<Observation>,
    /// The observation of the right log.
    pub right: Option<Observation>,
}

impl ObservationLog {
    /// A log of `observations`, sorted.
    #[must_use]
    pub fn new(mut observations: Vec<Observation>) -> Self {
        observations.sort();
        Self(observations)
    }

    /// The observations, in order.
    #[must_use]
    pub fn as_slice(&self) -> &[Observation] {
        &self.0
    }

    /// The first difference between two logs, or `None` when they are equal.
    #[must_use]
    pub fn first_difference(&self, other: &Self) -> Option<Difference> {
        let longest = self.0.len().max(other.0.len());
        (0..longest).find_map(|i| {
            let (a, b) = (self.0.get(i), other.0.get(i));
            (a != b).then(|| Difference {
                left: a.cloned(),
                right: b.cloned(),
            })
        })
    }

    /// The texts of the system messages that `player` saw.
    #[must_use]
    pub fn messages(&self, player: &str) -> Vec<&str> {
        self.0
            .iter()
            .filter(|o| o.kind == "message" && o.subject == player)
            .map(|o| o.value.as_str())
            .collect()
    }

    /// The observations of one kind.
    #[must_use]
    pub fn of_kind(&self, kind: &str) -> Vec<&Observation> {
        self.0.iter().filter(|o| o.kind == kind).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn obs() -> impl Strategy<Value = Observation> {
        (0u64..4, "[ab]", "[xy]", "[0-9]{0,2}").prop_map(|(step, subject, kind, value)| {
            Observation {
                step,
                subject,
                kind,
                value,
            }
        })
    }

    proptest! {
        #[test]
        fn the_order_inside_a_step_does_not_matter(mut list in proptest::collection::vec(obs(), 0..20)) {
            let a = ObservationLog::new(list.clone());
            list.reverse();
            prop_assert_eq!(a.first_difference(&ObservationLog::new(list)), None);
        }

        #[test]
        fn any_changed_observation_differs(list in proptest::collection::vec(obs(), 1..20), at in any::<usize>()) {
            let a = ObservationLog::new(list.clone());
            let mut changed = list;
            let i = at % changed.len();
            changed[i].value.push('!');
            prop_assert!(a.first_difference(&ObservationLog::new(changed)).is_some());
        }
    }
}
