//! Writing certificate files: never over an existing one, keys owner-only.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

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

/// A file that one writer at a time writes anew, through a new file beside
/// it, so that a reader sees the old file or the new one. Holding it keeps
/// other writers out, so take it before reading what the new file builds on.
pub(super) struct Rewrite {
    path: PathBuf,
    beside: PathBuf,
    file: File,
    written: bool,
}

impl Rewrite {
    pub(super) fn of(path: PathBuf) -> Result<Self, LinkError> {
        let mut beside = path.as_os_str().to_owned();
        beside.push(".tmp");
        let beside = PathBuf::from(beside);
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&beside)
            .map_err(|e| LinkError::Certificate(format!("{}: {e}", beside.display())))?;
        Ok(Self {
            path,
            beside,
            file,
            written: false,
        })
    }

    pub(super) fn write(mut self, content: &str) -> Result<(), LinkError> {
        self.file
            .write_all(content.as_bytes())
            .and_then(|()| self.file.sync_all())
            .and_then(|()| std::fs::rename(&self.beside, &self.path))
            .map_err(|e| LinkError::Certificate(format!("{}: {e}", self.path.display())))?;
        self.written = true;
        Ok(())
    }
}

impl Drop for Rewrite {
    fn drop(&mut self) {
        // After `write` a file beside is another writer's.
        if !self.written {
            drop(std::fs::remove_file(&self.beside));
        }
    }
}
