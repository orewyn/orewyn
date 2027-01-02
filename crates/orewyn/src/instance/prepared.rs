//! `data/vanilla/<version>/prepared.bin`: the tables that a start makes from the vanilla
//! files, so that the next start does not parse them again
//! ([ADR-2971](../../../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).

use std::fmt::Display;
use std::io;
use std::path::Path;

use anyhow::Context as _;
use orewyn_prepared::{Identity, Prepared, Refused};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::version::VERSION_NAME;

mod blocks;
mod sections;
mod worlds;

pub(crate) use blocks::{block_data, block_tables, collision, light, picks, states};
use sections::Section;
pub(crate) use sections::{BLOCKS, CONTENT, ITEMS, LOOT, NETWORK, REPORT};
pub(crate) use worlds::{path_data, paths, spawn};

/// The file of `data/vanilla/<version>/`.
const FILE: &str = "prepared.bin";
/// The hash of this build's code, which its build script makes.
const CODE: &str = env!("OREWYN_CODE_HASH");

/// The table of `section`: from the file when it has one that fits this build and data, or
/// else from `build`, after which the file is written. A file that cannot be written costs a
/// warning.
///
/// # Errors
///
/// `build` fails.
pub(crate) fn keep<T: Serialize + DeserializeOwned>(
    data_dir: &Path,
    section: &Section<T>,
    build: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let folder = data_dir.join(VERSION_NAME);
    let path = folder.join(FILE);
    let extraction = std::fs::read_to_string(folder.join("extraction.sha256")).unwrap_or_default();
    let identity = Identity {
        version: VERSION_NAME,
        extraction: extraction.trim(),
        code: CODE,
    };
    let mut file = orewyn_prepared::read(&path, &identity)
        .inspect_err(|why| {
            // A missing file is the first start.
            if !matches!(why, Refused::Io(e) if e.kind() == io::ErrorKind::NotFound) {
                report(&path, why);
            }
        })
        .ok();
    if let Some(file) = &mut file {
        match decode(file, section.name) {
            Ok(Some(table)) => return Ok(table),
            Ok(None) => {}
            Err(why) => report(&path, &why),
        }
    }
    let table = build()?;
    // ponytail: each section that is made again writes the file again. Make all that are
    // missing and write once when there are several.
    if let Err(why) = store(&path, &identity, section.name, &table, file.as_mut()) {
        tracing::warn!(
            file.path = %path.display(),
            exception.message = %why,
            "the prepared data file cannot be written, so the next start is no faster"
        );
    }
    Ok(table)
}

/// The table of the section `name`, or `None` when the file has no such section.
fn decode<T: DeserializeOwned>(file: &mut Prepared, name: &str) -> anyhow::Result<Option<T>> {
    let Some(bytes) = file.section(name)? else {
        return Ok(None);
    };
    let table = postcard::from_bytes(&bytes).context("a section of it is no table")?;
    Ok(Some(table))
}

/// Writes the file with `table` as the section `name`, and the sections of `other`.
fn store<T: Serialize>(
    path: &Path,
    identity: &Identity<'_>,
    name: &str,
    table: &T,
    other: Option<&mut Prepared>,
) -> io::Result<()> {
    let mut sections = Vec::new();
    if let Some(file) = other {
        let names: Vec<String> = file.names().map(str::to_owned).collect();
        for kept in names.into_iter().filter(|kept| kept != name) {
            if let Ok(Some(bytes)) = file.section(&kept) {
                sections.push((kept, bytes));
            }
        }
    }
    let bytes = postcard::to_allocvec(table).map_err(io::Error::other)?;
    sections.push((name.to_owned(), bytes));
    let sections: Vec<_> = sections.iter().map(|(n, b)| (&**n, &**b)).collect();
    orewyn_prepared::write(path, identity, &sections)
}

/// Says why a file that is there is made again.
fn report(path: &Path, why: &dyn Display) {
    tracing::info!(
        file.path = %path.display(),
        exception.message = %why,
        "the prepared data file is made again"
    );
}

#[cfg(test)]
mod tests;
