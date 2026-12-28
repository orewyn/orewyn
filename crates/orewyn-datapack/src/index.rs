//! Every file of the packs by its path, so that a reader can list them and take the file of
//! one pack and not only the winner.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use crate::{Packs, Set};
use crate::source::Found;

/// For each path, the packs that have it, lowest first, each with the file's name in it.
pub(crate) type Index = BTreeMap<String, Vec<(usize, String)>>;

impl Set {
    /// Built on first use. A file that a filter of a higher pack hides is not in it.
    fn index(&self) -> &Index {
        self.index.get_or_init(|| {
            let mut index = Index::new();
            for (at, pack) in self.ordered.iter().enumerate() {
                index.retain(|file, _| !pack.hides(file));
                for (file, stored) in pack.files() {
                    index.entry(file).or_default().push((at, stored));
                }
            }
            index
        })
    }
}

impl Packs {
    /// The names directly in `folder`, such as `data/acme/function`, sorted. A folder ends
    /// with `/`. The empty string is the top, which holds `data/`.
    #[must_use]
    pub fn list(&self, folder: &str) -> Vec<String> {
        let prefix = match folder.trim_end_matches('/') {
            "" => String::new(),
            folder => format!("{folder}/"),
        };
        let set = self.set();
        let under = set.index().range(prefix.clone()..);
        let names: BTreeSet<&str> = under
            .map_while(|(path, _)| path.strip_prefix(&prefix))
            .filter_map(|rest| rest.split_inclusive('/').next())
            .collect();
        names.into_iter().map(str::to_owned).collect()
    }

    /// How many packs give the file `path`.
    #[must_use]
    pub fn copies(&self, path: &str) -> usize {
        self.set().index().get(path).map_or(0, Vec::len)
    }

    /// The file `path` of the `copy`th pack that has it, the lowest first, so that the last
    /// one is what [`Packs::find`] gives. A link that leaves its pack is not followed. `None`
    /// if there is no such copy.
    #[must_use]
    pub fn read_copy(&self, path: &str, copy: usize, max: u64) -> Option<Found> {
        let set = self.set();
        let (at, stored) = set.index().get(path)?.get(copy)?;
        let pack = set.ordered.get(*at)?;
        if pack.leaves_by_link(stored) {
            return Some(Err(io::Error::other("a link that leaves its pack")));
        }
        pack.read_stored(stored, max)
    }
}
