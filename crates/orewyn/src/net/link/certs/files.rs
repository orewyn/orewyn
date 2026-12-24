//! Writing certificate files: never over an existing one, keys owner-only.

use std::fs::{DirBuilder, OpenOptions};
use std::io::Write as _;
use std::path::Path;

use crate::net::link::error::LinkError;

/// Creates `dir` if needed (owner-only) and writes the files. Refuses before
/// writing anything when one of them exists.
pub(super) fn create(
    dir: &Path,
    keys: &[(&str, &str)],
    public: &[(&str, &str)],
) -> Result<(), LinkError> {
    let fail =
        |path: &Path, e: std::io::Error| LinkError::Certificate(format!("{}: {e}", path.display()));
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir).map_err(|e| fail(dir, e))?;
    for (name, _) in keys.iter().chain(public) {
        let path = dir.join(name);
        if path.exists() {
            return Err(fail(&path, std::io::ErrorKind::AlreadyExists.into()));
        }
    }
    let keys = keys.iter().map(|f| (f, 0o600));
    let public = public.iter().map(|f| (f, 0o644));
    for ((name, content), mode) in keys.chain(public) {
        let path = dir.join(name);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        // ponytail: on Windows the file takes the folder's access list; set an
        // owner-only list there when Windows clusters are supported.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, mode);
        #[cfg(not(unix))]
        let _ = mode;
        options
            .open(&path)
            .and_then(|mut file| file.write_all(content.as_bytes()))
            .map_err(|e| fail(&path, e))?;
    }
    Ok(())
}
