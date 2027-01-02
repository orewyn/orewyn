//! How what is hidden splits by world: by who does not see it.

use std::sync::Arc;

use super::Hidden;
use crate::kernel::split::{Part, Split};

impl Split for Hidden {
    fn split(&mut self, part: &Part) -> Self {
        let Self { rules, unseen } = self;
        Self {
            // A part only reads the rules, so it shares them. The tick thread sets them.
            rules: Arc::clone(rules),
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

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    use uuid::Uuid;

    use super::Hidden;
    use crate::kernel::split::{Part, Split};
    use crate::kernel::tracking::rules::Subject;
    use crate::kernel::worlds::Sight;

    #[test]
    fn a_part_hides_what_the_whole_hides() {
        let mut hidden = Hidden::default();
        let player = Uuid::from_u128(1);
        let subject = Subject::Player(player);
        Arc::make_mut(&mut hidden.rules).set("p", None, &subject, Sight::Unlisted);
        let part = Part::new(BTreeSet::from(["a".to_owned()]), &BTreeMap::new(), 0, 1);
        let away = hidden.split(&part);
        assert!(away.vanished(player));
        hidden.join(away);
        assert!(hidden.vanished(player));
    }
}
