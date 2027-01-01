//! How what is hidden splits by world: by who does not see it.

use super::Hidden;
use crate::kernel::split::{Part, Split};

impl Split for Hidden {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            // The rules of the plugins, which the pass resolves.
            rules: _rules,
            unseen,
        } = self;
        Self {
            rules: super::Rules::default(),
            unseen: unseen.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            rules: _rules,
            unseen,
        } = other;
        self.unseen.join(unseen);
    }
}
