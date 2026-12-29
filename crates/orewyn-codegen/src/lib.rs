//! Turns `schema/java/` into the Rust of the packet codecs and of the version constants. The
//! build scripts run it, so what it writes is not committed.

mod emit;
#[allow(
    missing_docs,
    reason = "the fields mirror the keys of schema/README.md, read by xtask alone"
)]
pub mod schema;
mod ty;
mod verify;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Deserialize)]
struct VersionFile {
    protocol: u32,
    name: String,
    data_version: i32,
    data_pack_format: [u32; 2],
    resource_pack_format: [u32; 2],
    series: String,
    build_time: String,
}

/// The schema for the version in `schema/java/version.toml`.
#[allow(missing_docs, reason = "the fields are the keys of version.toml")]
pub struct Current {
    pub protocol: u32,
    pub version_name: String,
    pub data_version: i32,
    pub data_pack_format: [u32; 2],
    pub schema: schema::Schema,
}

fn version(dir: &Path) -> Result<VersionFile> {
    let path = dir.join("version.toml");
    let text = fs::read_to_string(&path).with_context(|| path.display().to_string())?;
    toml::from_str(&text).context("version.toml")
}

/// Reads the schema in `dir` and checks that its names resolve.
///
/// # Errors
///
/// Fails on a file that cannot be read or parsed, and on a name that does not resolve.
pub fn load(dir: &Path) -> Result<Current> {
    let version = version(dir)?;
    let schema = schema::load(dir, version.protocol)?;
    verify::check_names(&schema)?;
    Ok(Current {
        protocol: version.protocol,
        version_name: version.name,
        data_version: version.data_version,
        data_pack_format: version.data_pack_format,
        schema,
    })
}

/// Checks the packet IDs of `current` against the vanilla report of the workspace at `root`,
/// when `cargo xtask extract-data` has written it. Gives the path of the report otherwise.
///
/// # Errors
///
/// Fails when the schema and the report differ.
pub fn verify(root: &Path, current: &Current) -> Result<Option<PathBuf>> {
    verify::verify_against_report(root, &current.version_name, &current.schema)
}

/// Writes the codecs of the schema in `dir` into `out`, which is emptied first.
///
/// # Errors
///
/// Fails on a bad schema and on a file that cannot be written.
pub fn write_codecs(dir: &Path, out: &Path) -> Result<()> {
    let current = load(dir)?;
    let states: Vec<&str> = schema::STATES
        .iter()
        .copied()
        .filter(|s| current.schema.packets.iter().any(|p| p.state == *s))
        .collect();
    if out.exists() {
        fs::remove_dir_all(out).with_context(|| out.display().to_string())?;
    }
    for (name, content) in emit::files(&current.schema, &states) {
        let path = out.join(name);
        fs::create_dir_all(path.parent().context("no parent")?)?;
        fs::write(&path, content).with_context(|| path.display().to_string())?;
    }
    Ok(())
}

/// Writes the version constants of `dir` into the file `out`.
///
/// # Errors
///
/// Fails on a bad `version.toml` and on a file that cannot be written.
pub fn write_version(dir: &Path, out: &Path) -> Result<()> {
    let v = version(dir)?;
    let content = emit::version_file(&emit::Release {
        protocol: v.protocol,
        name: &v.name,
        data_version: v.data_version,
        data_packs: v.data_pack_format,
        resource_packs: v.resource_pack_format,
        series: &v.series,
        build_time: &v.build_time,
    });
    fs::write(out, content).with_context(|| out.display().to_string())
}
