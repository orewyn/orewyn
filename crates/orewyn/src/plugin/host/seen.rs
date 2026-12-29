//! Which of the packages that compiled at the same time came from the cache. Wasmtime counts
//! the hits of its cache, but not for each component. When every package hit or none did, the
//! count says it all. When only some did, a mark tells them apart: an empty file in the cache
//! directory for each package that this build of orewyn has compiled.

use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::PathBuf;

use sha2::{Digest as _, Sha256};

use crate::plugin::host::compile::Built;
use crate::plugin::host::discover::Package;
use crate::plugin::host::engine::HostEngine;

/// The directory of the marks in the cache directory. Wasmtime cleans its own directory, so
/// the marks are not in it.
const MARKS: &str = "seen";

/// What was known before the compile.
pub(crate) struct Seen {
    hits: usize,
    marks: Vec<PathBuf>,
    marked: Vec<bool>,
}

impl Seen {
    pub(crate) fn before(engine: &HostEngine, packages: &[&Package]) -> Self {
        let marks: Vec<PathBuf> = match engine.cache_dir() {
            Some(dir) => {
                let mut settings = DefaultHasher::new();
                engine
                    .engine()
                    .precompile_compatibility_hash()
                    .hash(&mut settings);
                let settings = settings.finish();
                let marks = dir.join(MARKS);
                packages
                    .iter()
                    .map(|p| marks.join(format!("{}-{settings:016x}", digest(&p.bytes))))
                    .collect()
            }
            None => Vec::new(),
        };
        Self {
            hits: engine.cache_hits(),
            marked: marks.iter().map(|m| m.exists()).collect(),
            marks,
        }
    }

    /// Notes in each of `built` whether it came from the cache, and marks the compiled ones.
    pub(crate) fn after(self, engine: &HostEngine, mut built: Vec<Built>) -> Vec<Built> {
        let hits = engine.cache_hits().saturating_sub(self.hits);
        let all = hits >= built.len();
        for (b, marked) in built.iter_mut().zip(&self.marked) {
            if all || (hits > 0 && *marked) {
                b.found_in_cache();
            }
        }
        for (b, mark) in built.iter().zip(&self.marks) {
            if b.component.is_ok() {
                note(mark);
            }
        }
        built
    }
}

/// Writes a mark. A mark that cannot be written only makes a later log line less exact.
fn note(mark: &std::path::Path) {
    if let Some(dir) = mark.parent() {
        let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(mark, []));
    }
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}
