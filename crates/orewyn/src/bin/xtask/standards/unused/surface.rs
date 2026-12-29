//! What is for tests on purpose. An item says so on the line above it,
//! `// test surface: <reason>`, a file in its module docs, `//! test surface:
//! <reason>`, and a crate with `test-surface = "<reason>"` in
//! `[package.metadata.standards]`.

use std::collections::BTreeSet;

use super::super::sources::Source;

const ITEM: &str = "// test surface: ";
const FILE: &str = "//! test surface: ";

/// The marks of one file, and which of them excuse an item.
pub(super) struct Marks {
    /// The line of the mark of the whole file.
    file: Option<usize>,
    items: BTreeSet<usize>,
    used: BTreeSet<usize>,
}

impl Marks {
    pub(super) fn of(source: &Source) -> Self {
        let lines = || (1..).zip(source.text.lines().map(str::trim_start));
        Self {
            file: lines().find(|(_, l)| l.starts_with(FILE)).map(|(n, _)| n),
            items: lines()
                .filter(|(_, l)| l.starts_with(ITEM))
                .map(|(n, _)| n)
                .collect(),
            used: BTreeSet::new(),
        }
    }

    /// Whether a mark lets the item on line `number` be for tests alone.
    pub(super) fn excuses(&mut self, number: usize) -> bool {
        let above = number.checked_sub(1).filter(|n| self.items.contains(n));
        let mark = above.or(self.file);
        self.used.extend(mark);
        mark.is_some()
    }

    /// The lines of the marks that excuse nothing.
    pub(super) fn idle(&self) -> impl Iterator<Item = usize> {
        let marks = self.items.iter().copied().chain(self.file);
        marks.filter(|n| !self.used.contains(n))
    }
}
