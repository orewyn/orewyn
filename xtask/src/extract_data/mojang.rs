//! Mojang's version manifest and downloads, checked by SHA-1.

use std::fmt::Write as _;
use std::io::Read;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha1::{Digest, Sha1};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Deserialize)]
pub struct Manifest {
    pub latest: Latest,
    pub versions: Vec<ManifestVersion>,
}

#[derive(Deserialize)]
pub struct Latest {
    pub release: String,
}

#[derive(Deserialize)]
pub struct ManifestVersion {
    pub id: String,
    pub url: String,
    pub sha1: String,
    /// `release`, `snapshot`, `old_beta` or `old_alpha`.
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Deserialize)]
pub struct VersionInfo {
    pub downloads: Downloads,
    #[serde(rename = "javaVersion")]
    pub java_version: JavaVersion,
}

#[derive(Deserialize)]
pub struct Downloads {
    pub server: Download,
}

#[derive(Deserialize)]
pub struct Download {
    pub url: String,
    pub sha1: String,
}

#[derive(Deserialize)]
pub struct JavaVersion {
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

/// The release that came out before release `id`.
pub fn previous_release(id: &str) -> Result<String> {
    let manifest: Manifest = get_json(MANIFEST_URL)?;
    manifest
        .versions
        .iter()
        .filter(|v| v.kind == "release")
        .skip_while(|v| v.id != id)
        .nth(1)
        .map(|v| v.id.clone())
        .with_context(|| format!("no release before {id} in the Mojang version manifest"))
}

/// The server download and the Java version of release `id` (or the latest).
pub fn find_release(id: Option<&str>) -> Result<(String, VersionInfo)> {
    let manifest: Manifest = get_json(MANIFEST_URL)?;
    let id = id.map_or_else(|| manifest.latest.release.clone(), String::from);
    let entry = manifest
        .versions
        .iter()
        .find(|v| v.id == id)
        .with_context(|| format!("version {id} is not in the Mojang version manifest"))?;
    let bytes = get_bytes(&entry.url)?;
    check_sha1(&bytes, &entry.sha1, &entry.url)?;
    Ok((id, serde_json::from_slice(&bytes)?))
}

/// The whole version file of release `id`, for what [`VersionInfo`] leaves out.
pub fn version_json(id: &str) -> Result<serde_json::Value> {
    let manifest: Manifest = get_json(MANIFEST_URL)?;
    let entry = manifest
        .versions
        .iter()
        .find(|v| v.id == id)
        .with_context(|| format!("version {id} is not in the Mojang version manifest"))?;
    let bytes = get_bytes(&entry.url)?;
    check_sha1(&bytes, &entry.sha1, &entry.url)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn get_bytes(url: &str) -> Result<Vec<u8>> {
    let mut body = ureq::get(url)
        .call()
        .with_context(|| format!("GET {url}"))?
        .into_body();
    let mut bytes = Vec::new();
    body.as_reader().read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn get_json<T: for<'de> Deserialize<'de>>(url: &str) -> Result<T> {
    Ok(serde_json::from_slice(&get_bytes(url)?)?)
}

fn sha1_hex(bytes: &[u8]) -> String {
    Sha1::digest(bytes).iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn check_sha1(bytes: &[u8], expected: &str, what: &str) -> Result<()> {
    let actual = sha1_hex(bytes);
    if actual != expected {
        bail!("SHA-1 mismatch for {what}: expected {expected}, got {actual}");
    }
    Ok(())
}

/// Downloads `url` to `path` unless a file with the right SHA-1 is there.
pub fn download_checked(url: &str, sha1: &str, path: &std::path::Path) -> Result<()> {
    if std::fs::read(path).is_ok_and(|b| sha1_hex(&b) == sha1) {
        return Ok(());
    }
    eprintln!("downloading {url}");
    let bytes = get_bytes(url)?;
    check_sha1(&bytes, sha1, url)?;
    std::fs::write(path, bytes)?;
    Ok(())
}
