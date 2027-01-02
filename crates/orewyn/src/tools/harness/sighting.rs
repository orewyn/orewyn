//! The entities that a watching player sees, and what a test asks about them.

use crate::tools::harness::client::{Shared, push};
use crate::tools::harness::view::View;
use crate::tools::testclient::TestClient;

/// The kind of the observations.
pub(crate) const KIND: &str = "entity";

/// An entity that a watching player saw at the end of a step.
#[derive(Debug, Clone, PartialEq)]
pub struct Sighting {
    /// The step.
    pub step: u64,
    /// The entity type without `minecraft:`, such as `pig`.
    pub kind: String,
    /// Where it stood.
    pub at: [f64; 3],
}

/// Records `kind x,y,z` for each entity that `name`'s client shows and that is no player.
///
/// `ponytail:` a rider stays where it was when it mounted, for the test client does not move
/// it with its vehicle. Upgrade path: follow `SetPassengers` in the test client.
pub(crate) fn note(client: &TestClient, shared: &Shared, name: &str, step: u64) {
    for e in client.entities() {
        let kind = shared.kinds.get(&e.kind).map_or("unknown", String::as_str);
        let (x, y, z) = e.position;
        if kind != "player" {
            let value = format!("{kind} {x:.1},{y:.1},{z:.1}");
            push(&shared.log, step, name, KIND, value);
        }
    }
}

fn parse(step: u64, value: &str) -> Option<Sighting> {
    let (kind, at) = value.split_once(' ')?;
    let mut axes = at.split(',').map(str::parse);
    let at = [axes.next()?.ok()?, axes.next()?.ok()?, axes.next()?.ok()?];
    Some(Sighting {
        step,
        kind: kind.to_owned(),
        at,
    })
}

impl View {
    /// What `player` saw of the entities that are no player, in step order. Only a player that
    /// [`Scenario::watch_entities`](crate::tools::harness::Scenario::watch_entities) names sees any.
    #[must_use]
    pub fn entities(&self, player: &str) -> Vec<Sighting> {
        self.log()
            .of_kind(KIND)
            .into_iter()
            .filter(|o| o.subject == player)
            .filter_map(|o| parse(o.step, &o.value))
            .collect()
    }

    /// The first step at which `player` saw an entity of this `kind` within `distance` blocks of
    /// `target`. `None` when no entity got there before the run ended.
    #[must_use]
    pub fn reached(
        &self,
        player: &str,
        kind: &str,
        target: [f64; 3],
        distance: f64,
    ) -> Option<u64> {
        let near = |s: &Sighting| {
            let far: f64 = s.at.iter().zip(target).map(|(a, b)| (a - b).powi(2)).sum();
            s.kind == kind && far <= distance * distance
        };
        self.entities(player)
            .iter()
            .find(|s| near(s))
            .map(|s| s.step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::harness::observe::{Observation, ObservationLog};

    fn view(values: &[(u64, &str)]) -> View {
        let observations = values.iter().map(|&(step, value)| Observation {
            step,
            subject: "alice".to_owned(),
            kind: KIND.to_owned(),
            value: value.to_owned(),
        });
        View {
            log: ObservationLog::new(observations.collect()),
            calls: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn an_entity_reaches_a_target_at_the_first_step_it_is_near_it() {
        let view = view(&[
            (1, "pig 8.5,64.0,0.5"),
            (2, "pig 2.0,64.0,0.5"),
            (3, "pig 0.5,64.0,0.5"),
        ]);
        let target = [0.5, 64.0, 0.5];
        assert_eq!(view.reached("alice", "pig", target, 2.0), Some(2));
        assert_eq!(view.reached("alice", "cow", target, 2.0), None);
        assert_eq!(view.reached("bob", "pig", target, 2.0), None);
        assert_eq!(view.entities("alice").len(), 3);
    }
}
