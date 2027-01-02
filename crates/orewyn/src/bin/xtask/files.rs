//! File system helpers that several tasks share.

use std::path::{Path, PathBuf};
use std::{fs, io};

pub use orewyn::extract::copy_dir;

/// Every file below `dir`, sorted by path, without the folders named in `skip`.
pub fn walk(dir: &Path, skip: &[&str]) -> io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if !path.is_dir() {
                out.push(path);
            } else if path
                .file_name()
                .is_none_or(|n| skip.iter().all(|s| n != *s))
            {
                folders.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Removes `dir` and everything in it, if it is there.
pub fn remove_dir(dir: &Path) -> io::Result<()> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}
/// Copies a world folder, without the lock of the server that wrote it.
pub fn copy_world(from: &Path, to: &Path) -> anyhow::Result<()> {
    copy_dir(from, to)?;
    let _ = fs::remove_file(to.join("session.lock"));
    Ok(())
}
