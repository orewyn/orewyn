//! The host contract `host:vanilla-data/files`: a plugin reads the extracted vanilla data
//! ([ADR-0557](../../../docs/adr/ADR-0557-plugins-read-the-vanilla-data.md)).
//!
//! It needs no world, so a job has it too.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use orewyn_shared::world::BlockRegistry;
use wasmtime::component::LinkerInstance;

use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::val::link_dynamic;

/// The most bytes that one `read` answers with.
const PART: u64 = 1 << 20;
/// The most bytes of files that the host keeps.
///
/// `ponytail:` nothing leaves the cache; a file that no longer fits is read from disk for
/// each part. Upgrade path: drop the file that was read longest ago.
const CACHE: u64 = 128 << 20;

/// The vanilla data of one instance, shared by all its plugins.
#[derive(Default)]
pub struct VanillaFiles {
    /// `data/vanilla/<version>`; `None` when the instance has no data folder.
    dir: Option<PathBuf>,
    /// `dir` with its links resolved, once the data is known to be current.
    root: OnceLock<PathBuf>,
    cache: Mutex<Cache>,
    /// The block registry as `blocks` answers it.
    packed: OnceLock<Vec<u8>>,
}

#[derive(Default)]
struct Cache {
    /// By the path inside the data folder with its links resolved, so that no other spelling
    /// of it takes room of its own. A plugin that asks for that path costs no system call.
    files: BTreeMap<OsString, Arc<[u8]>>,
    bytes: u64,
}

impl VanillaFiles {
    /// The data under `data_dir`, the config's `data-dir`.
    #[must_use]
    pub fn new(data_dir: &Path) -> Arc<Self> {
        Arc::new(Self {
            dir: Some(data_dir.join(crate::version::VERSION_NAME)),
            ..Self::default()
        })
    }

    /// Has `blocks` answer with the registry of the instance, so that it parses no report.
    /// It is packed here, so that no plugin waits for that.
    pub(crate) fn set_blocks(&self, blocks: &BlockRegistry) {
        match blocks.packed() {
            Ok(packed) => _ = self.packed.get_or_init(|| packed),
            Err(why) => tracing::warn!(
                exception.message = %why,
                "the block registry was not packed, so the report is read for it"
            ),
        }
    }

    fn blocks(&self) -> Result<Vec<u8>, String> {
        if let Some(packed) = self.packed.get() {
            return Ok(packed.clone());
        }
        let (report, _) = self.file("reports/blocks.json")?;
        let text = std::fs::read_to_string(report).map_err(|e| e.to_string())?;
        let packed = BlockRegistry::from_report(&text).and_then(|b| b.packed());
        let packed = packed.map_err(|e| e.to_string())?;
        Ok(self.packed.get_or_init(|| packed).clone())
    }

    fn root(&self) -> Result<&Path, String> {
        if let Some(root) = self.root.get() {
            return Ok(root);
        }
        let none = || "this instance has no vanilla data".to_owned();
        let dir = self.dir.as_ref().ok_or_else(none)?;
        crate::extraction::check(dir).map_err(|e| e.to_string())?;
        if !dir.join("version.json").is_file() {
            return Err(none());
        }
        let root = dir.canonicalize().map_err(|_| none())?;
        Ok(self.root.get_or_init(|| root))
    }

    /// The file or folder `path` of the data. Nothing outside the data folder, by `..`, an
    /// absolute path or a link.
    fn resolve(&self, path: &str) -> Result<PathBuf, String> {
        let outside = || format!("`{path}` is not a path inside the vanilla data");
        let plain = Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        if !plain {
            return Err(outside());
        }
        let root = self.root()?;
        let found = unlinked(root, path).map_or_else(|| root.join(path).canonicalize(), Ok);
        let found = found.map_err(|_| format!("the vanilla data has no `{path}`"))?;
        if !found.starts_with(root) {
            return Err(outside());
        }
        Ok(found)
    }

    fn file(&self, path: &str) -> Result<(PathBuf, u64), String> {
        let found = self.resolve(path)?;
        let meta = found.metadata().map_err(|e| format!("`{path}`: {e}"))?;
        if !meta.is_file() {
            return Err(format!("`{path}` is not a file"));
        }
        Ok((found, meta.len()))
    }

    fn list(&self, folder: &str) -> Result<String, String> {
        let why = |e: std::io::Error| format!("`{folder}`: {e}");
        let mut names = Vec::new();
        for entry in std::fs::read_dir(self.resolve(folder)?).map_err(why)? {
            let entry = entry.map_err(why)?;
            let slash = if entry.path().is_dir() { "/" } else { "" };
            names.push(format!("{}{slash}", entry.file_name().to_string_lossy()));
        }
        names.sort_unstable();
        Ok(names.join("\n"))
    }

    fn cache(&self) -> MutexGuard<'_, Cache> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self, path: &str, offset: u64) -> Result<Vec<u8>, String> {
        let why = |e: std::io::Error| format!("`{path}`: {e}");
        if let Some(bytes) = self.cache().files.get(OsStr::new(path)) {
            return Ok(part(bytes, offset));
        }
        let (found, size) = self.file(path)?;
        let kept = found.strip_prefix(self.root()?).unwrap_or(&found);
        let mut cache = self.cache();
        if let Some(bytes) = cache.files.get(kept.as_os_str()) {
            return Ok(part(bytes, offset));
        }
        if cache.bytes.saturating_add(size) <= CACHE {
            let bytes: Arc<[u8]> = std::fs::read(&found).map_err(why)?.into();
            let answer = part(&bytes, offset);
            cache.bytes += bytes.len() as u64;
            cache.files.insert(kept.as_os_str().to_owned(), bytes);
            return Ok(answer);
        }
        drop(cache);
        let mut file = File::open(found).map_err(why)?;
        file.seek(SeekFrom::Start(offset)).map_err(why)?;
        let mut answer = Vec::new();
        file.take(PART).read_to_end(&mut answer).map_err(why)?;
        Ok(answer)
    }

    fn call(&self, function: &str, args: &[Value]) -> Result<Value, ContractError> {
        match (function, args) {
            ("list", [Value::Str(folder)]) => self.list(folder).map(Value::Str),
            ("size", [Value::Str(path)]) => self.file(path).map(|(_, size)| Value::U64(size)),
            ("read", [Value::Str(path), Value::U64(offset)]) => {
                self.read(path, *offset).map(Value::Bytes)
            }
            _ => return Err(bad(function)),
        }
        .map_err(failed)
    }
}

/// `path` below `root`, when it is spelled as a resolved path and no part of it is a link.
/// Only the parts below `root` are looked at, so this asks the system far less than
/// resolving every folder from the top does. The extracted data has no links.
fn unlinked(root: &Path, path: &str) -> Option<PathBuf> {
    let mut at = root.to_path_buf();
    for part in Path::new(path).components() {
        at.push(part);
        if at.symlink_metadata().ok()?.is_symlink() {
            return None;
        }
    }
    (at.as_os_str() == root.join(path).as_os_str()).then_some(at)
}

/// The part of `bytes` that starts at `offset`.
pub(super) fn part(bytes: &[u8], offset: u64) -> Vec<u8> {
    let start = usize::try_from(offset).unwrap_or(usize::MAX);
    let rest = bytes.get(start..).unwrap_or_default();
    let length = usize::try_from(PART).unwrap_or(usize::MAX);
    rest.get(..length).unwrap_or(rest).to_vec()
}

/// Defines `function` for one plugin. It only reads, so a decide handler may call it.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    files: &Arc<VanillaFiles>,
) -> wasmtime::Result<()> {
    let (files, name) = (Arc::clone(files), function.to_owned());
    // Static types: as dynamic values each byte of a part is one `Val`, and a report of some
    // MiB takes most of a second ([ADR-0313](../../../docs/adr/ADR-0313-calls-have-static-types.md)).
    if function == "read" {
        return def.func_wrap(function, move |_, (path, offset): (String, u64)| {
            let answered = files.read(&path, offset);
            Ok((answered.map_err(|why| failed(why).to_string()),))
        });
    }
    if function == "blocks" {
        return def.func_wrap(function, move |_, (): ()| {
            Ok((files.blocks().map_err(|why| failed(why).to_string()),))
        });
    }
    link_dynamic(def, function, move |_, args| files.call(&name, args))
}

#[cfg(test)]
mod tests;
