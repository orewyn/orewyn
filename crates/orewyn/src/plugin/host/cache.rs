//! The compilation cache: how it is opened.

use std::io;
use std::path::{Path, PathBuf};

use wasmtime::{Cache, CacheConfig, Config};

/// The directory of the instance's own inside the cache directory. Its mode keeps everyone
/// else out of all that Wasmtime makes below it, whatever the umask.
const COMPILED: &str = "compiled";

/// Turns on Wasmtime's own compilation cache in `dir`
/// ([ADR-0065](../../docs/adr/ADR-0065-the-precompiled-plugin-cache.md)). An empty
/// path, or a directory that cannot be used, leaves it off: the host
/// compiles every package at every start.
///
/// The handle that comes back shares its count of hits with the engine.
pub(crate) fn open(config: &mut Config, dir: &Path) -> Option<(PathBuf, Cache)> {
    if dir.as_os_str().is_empty() {
        return None;
    }
    let compiled = dir.join(COMPILED);
    let probe = compiled.join(".orewyn-write-test");
    let usable = private_dir(dir, &compiled).and_then(|()| std::fs::write(&probe, b"orewyn"));
    if let Err(e) = usable {
        tracing::warn!(
            file.path = %dir.display(),
            exception.message = %e,
            "the plugin cache directory cannot be used; plugins compile at every start"
        );
        return None;
    }
    let _ = std::fs::remove_file(&probe);
    // Wasmtime takes only an absolute path, and the config's default is relative.
    let absolute = std::path::absolute(&compiled).unwrap_or(compiled);
    let mut cc = CacheConfig::new();
    cc.with_directory(absolute);
    match Cache::new(cc) {
        Ok(cache) => {
            config.cache(Some(cache.clone()));
            Some((dir.to_path_buf(), cache))
        }
        Err(e) => {
            tracing::warn!(
                file.path = %dir.display(),
                exception.message = %format_args!("{e:#}"),
                "the plugin cache did not open; plugins compile at every start"
            );
            None
        }
    }
}

/// Makes `compiled` in `dir` for its owner alone. The cache holds machine code that the
/// instance runs, so `dir` must not be one that another user can write to: that user could put
/// their own `compiled` there
/// ([ADR-0306](../../../../docs/adr/ADR-0306-limits-the-review-left-open.md)). The mode of `dir`
/// is not changed: the admin chose the path, and it may be one that others use. The mode of
/// `compiled` is set each time, which fails when another user owns it.
#[cfg(unix)]
fn private_dir(dir: &Path, compiled: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};

    let refused = |why: &str| io::Error::new(io::ErrorKind::PermissionDenied, why);
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true).mode(0o700);
    builder.create(dir)?;
    if std::fs::metadata(dir)?.permissions().mode() & 0o022 != 0 {
        return Err(refused(
            "other users can write to it; take the right away with chmod go-w",
        ));
    }
    builder.create(compiled)?;
    if !std::fs::symlink_metadata(compiled)?.is_dir() {
        return Err(refused("its compiled directory is a link"));
    }
    std::fs::set_permissions(compiled, std::fs::Permissions::from_mode(0o700))
}

/// Windows gives a new directory the rights of the one above it.
#[cfg(not(unix))]
fn private_dir(_: &Path, compiled: &Path) -> io::Result<()> {
    std::fs::create_dir_all(compiled)
}

#[cfg(all(test, unix))]
mod tests;
