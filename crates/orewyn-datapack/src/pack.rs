//! One pack: its source, with the overlays and the filter of its `pack.mcmeta`.

use std::collections::BTreeMap;
use std::path::Path;

use crate::MAX_FILES;
use crate::meta::{Filter, Meta};
use crate::source::{Found, Source};

/// The longest `pack.mcmeta` that is read.
const MAX_META: u64 = 64 * 1024;

#[derive(Debug)]
pub(crate) struct Pack {
    source: Source,
    /// The folders of the pack that hold `data/`, the one that wins first.
    prefixes: Vec<String>,
    filter: Filter,
}

/// The `pack.mcmeta` of `source`, or why it makes no pack.
fn meta(source: &Source, format: (u32, u32)) -> Result<Meta, String> {
    let mut reader = source.open().ok_or("the file cannot be opened")?;
    let found = reader.read("pack.mcmeta", MAX_META);
    let bytes = found
        .ok_or("it has no pack.mcmeta")?
        .map_err(|e| e.to_string())?;
    Meta::parse(&bytes, format)
}

/// Whether `file` could leave the folder of its pack.
fn leaves(file: &str) -> bool {
    file.split('/')
        .any(|p| matches!(p, "" | "." | "..") || p.contains('\\'))
}

impl Pack {
    /// The pack of `source`, unless it is left out, which the log then says.
    pub(crate) fn open(source: Source, format: (u32, u32)) -> Option<Self> {
        let meta = meta(&source, format).inspect_err(|why| {
            tracing::warn!(
                file.path = %source.path().display(),
                exception.message = %why,
                "a data pack is left out"
            );
        });
        let meta = meta.ok()?;
        if let Some(why) = &meta.ignored {
            tracing::warn!(
                file.path = %source.path().display(),
                exception.message = %why,
                "the filter of a data pack is not applied"
            );
        }
        let mut prefixes: Vec<String> = meta
            .overlays
            .iter()
            .rev()
            .map(|o| format!("{o}/"))
            .collect();
        prefixes.push(String::new());
        Some(Self {
            source,
            prefixes,
            filter: meta.filter,
        })
    }

    pub(crate) fn path(&self) -> &Path {
        self.source.path()
    }

    /// Whether it has a filter.
    pub(crate) fn filters(&self) -> bool {
        !self.filter.is_empty()
    }

    /// Whether the filter hides the file `data/<namespace>/<path>` of the packs below.
    pub(crate) fn hides(&self, file: &str) -> bool {
        let named = file.strip_prefix("data/").and_then(|f| f.split_once('/'));
        named.is_some_and(|(namespace, path)| self.filter.hides(namespace, path))
    }

    /// The file `file`, from the last overlay that has it.
    pub(crate) fn read(&self, file: &str, max: u64) -> Option<Found> {
        if leaves(file) {
            return None;
        }
        let mut reader = self.source.open()?;
        self.prefixes
            .iter()
            .find_map(|p| reader.read(&format!("{p}{file}"), max))
    }

    /// The file that the source stores as `stored`, a name that [`Pack::files`] gave.
    pub(crate) fn read_stored(&self, stored: &str, max: u64) -> Option<Found> {
        self.source.open()?.read(stored, max)
    }

    /// Whether `stored` is a link, or in one, that points out of the folder of the pack.
    pub(crate) fn leaves_by_link(&self, stored: &str) -> bool {
        let Source::Folder(root) = &self.source else {
            return false;
        };
        let real = |path: &Path| path.canonicalize().ok();
        match (real(root), real(&root.join(stored))) {
            (Some(root), Some(file)) => !file.starts_with(root),
            _ => false,
        }
    }

    /// The files under `data/`, each with its name in the source, at most [`MAX_FILES`].
    pub(crate) fn files(&self) -> BTreeMap<String, String> {
        let mut files = BTreeMap::new();
        let Some(reader) = self.source.open() else {
            return files;
        };
        for prefix in &self.prefixes {
            for name in reader.names(prefix, MAX_FILES - files.len()) {
                let stored = format!("{prefix}{name}");
                files.entry(name).or_insert(stored);
            }
        }
        files
    }

    /// Reads each `wanted` file in turn, opening a zip file once. `take` gets what was read
    /// and says how long the next file may be.
    pub(crate) fn read_each(
        &self,
        wanted: impl Fn(&str) -> bool,
        mut max: u64,
        mut take: impl FnMut(&str, Found) -> u64,
    ) {
        let files = self.files();
        let Some(mut reader) = self.source.open() else {
            return;
        };
        for (file, stored) in files.iter().filter(|(f, _)| wanted(f)) {
            if let Some(found) = reader.read(stored, max) {
                max = take(file, found);
            }
        }
    }
}
