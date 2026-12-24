//! Which advancements a client may see: done ones, what leads to them, and what
//! lies up to two steps beyond a done one.

use super::Progress;
use crate::vanilla::progress::Catalogue;
use crate::vanilla::progress::catalogue::AdvIdx;

/// How many ancestors are looked at for a done one.
const DEPTH: usize = 2;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Rule {
    Show,
    Hide,
    NoChange,
}

impl Progress {
    /// Re-evaluates one tree, calling `out` with each advancement and whether it
    /// is now visible. Returns whether anything in the subtree is done.
    pub(super) fn evaluate(
        &self,
        catalogue: &Catalogue,
        at: AdvIdx,
        path: &mut Vec<Rule>,
        out: &mut dyn FnMut(AdvIdx, bool),
    ) -> bool {
        let Some(a) = catalogue.advancement(at) else {
            return false;
        };
        let done = self.is_done(at);
        path.push(match &a.display {
            None => Rule::Hide,
            Some(_) if done => Rule::Show,
            Some(d) if d.hidden => Rule::Hide,
            Some(_) => Rule::NoChange,
        });
        let mut any_done = done;
        for &child in &a.children {
            any_done |= self.evaluate(catalogue, child, path, out);
        }
        out(at, any_done || near_shown(path));
        path.pop();
        any_done
    }
}

fn near_shown(path: &[Rule]) -> bool {
    path.iter()
        .rev()
        .take(DEPTH + 1)
        .find(|&&r| r != Rule::NoChange)
        .is_some_and(|&r| r == Rule::Show)
}

/// The path above a root: nothing shown, nothing hidden.
pub(super) fn start() -> Vec<Rule> {
    vec![Rule::NoChange; DEPTH + 1]
}
