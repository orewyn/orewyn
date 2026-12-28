//! The data packs of a world, found, ordered and filtered as vanilla does
//! ([ADR-0708](../../../docs/adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

pub use changes::{Changes, Loot};
pub use content::{Content, Document};
pub use dialog::Showing;
pub use source::{Found, read_file};
pub use tags::Tags;

mod changes;
mod classify;
mod content;
mod dialog;
mod index;
mod meta;
mod pack;
mod source;
mod tags;

use pack::Pack;
use source::Source;

/// The most files of one pack that are looked at.
pub const MAX_FILES: usize = 100_000;
/// The most bytes that [`Packs::each`] reads in all.
pub const MAX_TOTAL: u64 = 64 << 20;
/// The most kinds that one warning names.
const MAX_KINDS: usize = 32;

/// The packs that `level.dat` switches on, in their order, and those that it switches off.
/// Vanilla names the pack `datapacks/<name>` `file/<name>`.
#[derive(Debug, Default)]
pub struct Lists {
    /// `Data.DataPacks.Enabled`.
    pub enabled: Vec<String>,
    /// `Data.DataPacks.Disabled`.
    pub disabled: Vec<String>,
}

/// The packs that are read, the lowest first. A later one wins over an earlier one.
#[derive(Debug)]
pub struct Packs {
    ordered: Vec<Pack>,
    /// The bytes that [`Packs::each`] may still read.
    left: AtomicU64,
    index: OnceLock<index::Index>,
}

impl Default for Packs {
    fn default() -> Self {
        Self::of(Vec::new())
    }
}

/// The folders and zip files of `root`, each under the ID that vanilla gives it.
fn found(root: &Path) -> Vec<(String, PathBuf)> {
    let entries = std::fs::read_dir(root).into_iter().flatten().flatten();
    let mut found: Vec<_> = entries
        .map(|e| {
            let id = format!("file/{}", e.file_name().to_string_lossy());
            (id, e.path())
        })
        .collect();
    found.sort();
    found
}

/// Those of `found` that `lists` reads, in the order of the enabled list, then those that
/// neither list names, by name.
fn ordered(mut found: Vec<(String, PathBuf)>, lists: &Lists) -> Vec<PathBuf> {
    let off: BTreeSet<&String> = lists.disabled.iter().collect();
    found.retain(|(id, _)| !off.contains(id));
    let mut out = Vec::new();
    for id in &lists.enabled {
        if let Ok(at) = found.binary_search_by(|(other, _)| other.cmp(id)) {
            out.push(found.remove(at).1);
        } else if id.starts_with("file/") && !off.contains(id) {
            tracing::warn!(file.path = %id, "an enabled data pack is missing");
        }
    }
    out.extend(found.into_iter().map(|(_, path)| path));
    out
}

/// What a file of a pack is, by its folders: `recipe`, `tags/item`, `worldgen/biome`.
fn kind(file: &str) -> Option<String> {
    let mut parts = file.split('/').skip(2);
    let first = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    let deeper = match (first, rest.as_slice()) {
        (_, []) => return None,
        ("tags", ["worldgen", second, _, ..]) => format!("tags/worldgen/{second}"),
        ("tags" | "worldgen", [second, _, ..]) => format!("{first}/{second}"),
        _ => first.to_owned(),
    };
    Some(deeper.chars().take(64).collect())
}

impl Packs {
    fn of(packs: Vec<Pack>) -> Self {
        Self {
            ordered: packs,
            left: AtomicU64::new(MAX_TOTAL),
            index: OnceLock::new(),
        }
    }

    /// The packs of the folder `root`, as `lists` orders them, for a game whose data pack
    /// format is `format`. What is left out is named in the log.
    #[must_use]
    pub fn open(root: &Path, lists: &Lists, format: (u32, u32)) -> Self {
        let paths = ordered(found(root), lists).into_iter();
        let sources = paths.filter_map(Source::at);
        Self::of(sources.filter_map(|s| Pack::open(s, format)).collect())
    }

    /// The file `path`, such as `data/acme/recipe/a.json`, of the highest pack that has it.
    /// `None` if no pack has it, or a filter hides it.
    #[must_use]
    pub fn find(&self, path: &str, max: u64) -> Option<Found> {
        for pack in self.ordered.iter().rev() {
            if let Some(found) = pack.read(path, max) {
                return Some(found);
            }
            if pack.hides(path) {
                return None;
            }
        }
        None
    }

    /// Whether the filter of a pack hides the file `path` of everything below that pack,
    /// the vanilla data too.
    #[must_use]
    pub fn hides(&self, path: &str) -> bool {
        self.ordered.iter().any(|p| p.hides(path))
    }

    /// Reads each file that is `wanted` and that no filter hides, of every pack, the lowest
    /// pack first. A file is at most `max` bytes, and all files of all calls together are at
    /// most [`MAX_TOTAL`].
    pub fn each(&self, wanted: impl Fn(&str) -> bool, max: u64, mut take: impl FnMut(&str, Found)) {
        for (at, pack) in self.ordered.iter().enumerate() {
            let above = self.ordered.get(at + 1..).unwrap_or_default();
            let read = |file: &str| wanted(file) && !above.iter().any(|p| p.hides(file));
            let limit = || max.min(self.left.load(Ordering::Relaxed));
            pack.read_each(read, limit(), |file, found| {
                // A file that fails to read may have been inflated up to its limit, so it
                // counts (CWE-409).
                let used = found.as_ref().map_or_else(
                    |_| limit(),
                    |bytes| u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                );
                let left = self.left.load(Ordering::Relaxed).saturating_sub(used);
                self.left.store(left, Ordering::Relaxed);
                take(file, found);
                limit()
            });
        }
    }

    /// Warns once for each pack that holds a kind of file that is not in `read`. A kind of
    /// `read` that ends in `/` stands for every kind under it.
    pub fn warn_unread(&self, read: &[&str]) {
        for pack in &self.ordered {
            let files = pack.files();
            let kinds: BTreeSet<String> = files
                .keys()
                .filter_map(|f| kind(f))
                .filter(|k| {
                    !read
                        .iter()
                        .any(|r| k == r || (r.ends_with('/') && k.starts_with(r)))
                })
                .collect();
            if kinds.is_empty() {
                continue;
            }
            let named: Vec<&str> = kinds.iter().take(MAX_KINDS).map(String::as_str).collect();
            tracing::warn!(
                file.path = %pack.path().display(),
                minecraft.datapack.kinds = %named.join(", "),
                "a data pack holds kinds that are not read"
            );
        }
    }
}
