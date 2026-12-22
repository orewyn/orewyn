//! Where each shown advancement is drawn: the tidy tree layout that vanilla
//! uses (Buchheim's version of Reingold and Tilford), x by depth.

mod walk;

use super::{AdvIdx, Advancement};

/// Sets the position of every advancement in a tree whose root has a display.
pub(crate) fn run(advancements: &mut [Advancement]) {
    let roots: Vec<AdvIdx> = (0..)
        .map(AdvIdx)
        .zip(advancements.iter())
        .filter(|(_, a)| a.parent.is_none() && a.display.is_some())
        .map(|(i, _)| i)
        .collect();
    for root in roots {
        let mut tree = walk::Tree::new(advancements, root);
        for (advancement, x, y) in tree.layout() {
            if let Some(a) = advancements.get_mut(advancement.index()) {
                a.position = (x, y);
            }
        }
    }
}
