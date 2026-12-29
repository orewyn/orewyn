//! The `data` folder of a plugin crate: the registry entries and tags that go into its
//! package.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use orewyn::plugin::{DataFiles, MAX_DATA, MAX_DATA_FILES, Manifest};

use crate::data;
use crate::project;

/// The files under `dir`, each by its path from the crate's folder.
fn walk(dir: &Path, path: &str, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
    ensure!(
        out.len() <= MAX_DATA_FILES,
        "the data folder has more than {MAX_DATA_FILES} files"
    );
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let name = format!("{path}/{}", entry.file_name().to_string_lossy());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(&entry.path(), &name, out)?;
        } else {
            // A link could name a file outside the crate, which the package would publish.
            ensure!(kind.is_file(), "{name} is a link; put the file there");
            out.push((name, entry.path()));
        }
    }
    Ok(())
}

/// The files of the `data` folder of `krate`. A crate without one has none.
pub fn read(krate: &Path) -> Result<DataFiles> {
    let folder = krate.join("data");
    let mut files = DataFiles::new();
    if !folder.is_dir() {
        return Ok(files);
    }
    let mut found = Vec::new();
    walk(&folder, "data", &mut found)?;
    let mut bytes = 0;
    for (name, path) in found {
        let text = fs::read(&path).with_context(|| format!("reading {name}"))?;
        bytes += text.len();
        ensure!(bytes <= 4 * MAX_DATA, "the data folder is too large");
        let json = serde_json::from_slice(&text).with_context(|| name.clone())?;
        files.insert(name, json);
    }
    Ok(files)
}

/// Fails on a file that an instance would refuse.
pub fn check(manifests: &[Manifest]) -> Result<()> {
    if manifests.iter().all(|m| m.data.is_empty()) {
        return Ok(());
    }
    let named = std::env::var_os(data::VARIABLE).map(PathBuf::from);
    let data_dir = named.unwrap_or_else(|| project::own_checkout().join("data/vanilla"));
    let problems =
        orewyn::instance::check_plugin_data(&data_dir, manifests).with_context(|| {
            format!(
                "the files of the data folder are checked against the vanilla data: set {} to it",
                data::VARIABLE
            )
        })?;
    if !problems.is_empty() {
        bail!("{}", problems.join("\n"));
    }
    Ok(())
}
