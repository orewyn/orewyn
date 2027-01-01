//! Mojang's version manifest and downloads, checked by SHA-1.

use std::fmt::Write as _;
use std::io::Read;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use sha1::{Digest, Sha1};

/// No download is larger: the server jar is about 60 MB.
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;

/// How long Mojang has to take a connection and to answer.
const ANSWER: Duration = Duration::from_mins(1);
/// How long a whole download may take, on a slow line too.
const BODY: Duration = Duration::from_mins(30);

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Deserialize)]
struct Manifest {
    pub latest: Latest,
    pub versions: Vec<ManifestVersion>,
}

#[derive(Deserialize)]
struct Latest {
    pub release: String,
}

#[derive(Deserialize)]
struct ManifestVersion {
    pub id: String,
    pub url: String,
    pub sha1: String,
    /// `release`, `snapshot`, `old_beta` or `old_alpha`.
    #[serde(rename = "type")]
    pub kind: String,
}

/// What the manifest of a release says.
#[derive(Deserialize)]
pub struct VersionInfo {
    /// Its downloads.
    pub downloads: Downloads,
    /// The Java that it needs.
    #[serde(rename = "javaVersion")]
    pub java_version: JavaVersion,
}

/// The files of a release.
#[derive(Deserialize)]
pub struct Downloads {
    /// The server jar.
    pub server: Download,
}

/// One file of a release.
#[derive(Deserialize)]
pub struct Download {
    /// Where it is.
    pub url: String,
    /// Its SHA-1, in hexadecimal.
    pub sha1: String,
}

/// The Java that a release needs.
#[derive(Deserialize)]
pub struct JavaVersion {
    /// The major version, such as 25.
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

/// The release that came out before release `id`.
///
/// # Errors
///
/// The manifest cannot be read, or holds no release before `id`.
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
///
/// # Errors
///
/// The manifest cannot be read, or does not hold the release.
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

fn get_bytes(url: &str) -> Result<Vec<u8>> {
    let mut body = ureq::get(url)
        .config()
        .timeout_connect(Some(ANSWER))
        .timeout_recv_response(Some(ANSWER))
        .timeout_recv_body(Some(BODY))
        .build()
        .call()
        .with_context(|| format!("GET {url}"))?
        .into_body();
    let mut bytes = Vec::new();
    body.as_reader()
        .take(MAX_DOWNLOAD + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        u64::try_from(bytes.len())? <= MAX_DOWNLOAD,
        "GET {url}: more than {MAX_DOWNLOAD} bytes"
    );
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
///
/// # Errors
///
/// The download fails, has another SHA-1 or cannot be written.
pub fn download_checked(url: &str, sha1: &str, path: &std::path::Path) -> Result<()> {
    if std::fs::read(path).is_ok_and(|b| sha1_hex(&b) == sha1) {
        return Ok(());
    }
    let bytes = get_bytes(url)?;
    check_sha1(&bytes, sha1, url)?;
    std::fs::write(path, bytes)?;
    Ok(())
}
