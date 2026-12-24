//! Which entry a roll of a pool takes: `LootPool.addRandomItem`.

use super::{Candidate, Env, Roller};
use crate::vanilla::loot::entry::{Composite, Entry, Kind, Node, Pool};

impl<'t> Roller<'t> {
    /// One roll of a pool: the conditions are tested again each time.
    pub(super) fn choose(
        &mut self,
        pool: &'t Pool,
        env: &mut Env<'_, '_>,
    ) -> Option<Candidate<'t>> {
        let start = self.candidates.len();
        for entry in &pool.entries {
            self.expand(entry, env);
        }
        let found = self.candidates.get(start..).unwrap_or_default();
        let total = found
            .iter()
            .fold(0_i32, |sum, c| sum.saturating_add(c.weight));
        let chosen = match found {
            [] => None,
            [only] => Some(*only),
            _ if total <= 0 => None,
            _ => {
                let mut left = env.random.int(total);
                found.iter().copied().find(|c| {
                    left -= c.weight;
                    left < 0
                })
            }
        };
        self.candidates.truncate(start);
        chosen
    }

    /// Adds the entry's candidates; false when its condition failed.
    fn expand(&mut self, entry: &'t Entry, env: &mut Env<'_, '_>) -> bool {
        if entry.condition.as_ref().is_some_and(|c| !c.test(env)) {
            return false;
        }
        match &entry.node {
            Node::Leaf(leaf) => {
                #[expect(clippy::cast_precision_loss, reason = "weights are small")]
                let weight = leaf.weight as f32 + leaf.quality as f32 * env.context.luck;
                #[expect(clippy::cast_possible_truncation, reason = "Mth.floor")]
                let weight = weight.floor() as i32;
                let mut add = |item| {
                    if weight > 0 {
                        let candidate = Candidate { weight, leaf, item };
                        self.candidates.push(candidate);
                    }
                };
                match &leaf.kind {
                    Kind::Tag(items, true) => items.iter().for_each(|i| add(Some(i))),
                    _ => add(None),
                }
                true
            }
            Node::Composite(Composite::Alternatives, children) => {
                children.iter().any(|c| self.expand(c, env))
            }
            Node::Composite(Composite::Sequence, children) => {
                children.iter().all(|c| self.expand(c, env))
            }
            Node::Composite(Composite::Group, children) => {
                for child in children {
                    self.expand(child, env);
                }
                true
            }
        }
    }
}
