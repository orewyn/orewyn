//! File system helpers that several tasks share.

use std::path::{Path, PathBuf};
use std::{fs, io};

use anyhow::{Context, Result};

/// Copies the folder `src` and everything in it to `dst`, in name order.
pub fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    let mut entries: Vec<PathBuf> = fs::read_dir(src)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        let target = dst.join(path.file_name().context("no file name")?);
        if path.is_dir() {
            copy_dir(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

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
