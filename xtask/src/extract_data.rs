//! `cargo xtask extract-data`: download the official vanilla server, run its
//! data generator and copy what Loam needs into `data/vanilla/<version>/`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::{flag_value, workspace_root};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
/// Reports that Loam uses.
const REPORTS: [&str; 3] = ["packets.json", "blocks.json", "registries.json"];

#[derive(Deserialize)]
struct Manifest {
    latest: Latest,
    versions: Vec<ManifestVersion>,
}

#[derive(Deserialize)]
struct Latest {
    release: String,
}

#[derive(Deserialize)]
struct ManifestVersion {
    id: String,
    url: String,
    sha1: String,
}

#[derive(Deserialize)]
struct VersionInfo {
    downloads: Downloads,
    #[serde(rename = "javaVersion")]
    java_version: JavaVersion,
}

#[derive(Deserialize)]
struct Downloads {
    server: Download,
}

#[derive(Deserialize)]
struct Download {
    url: String,
    sha1: String,
}

#[derive(Deserialize)]
struct JavaVersion {
    #[serde(rename = "majorVersion")]
    major_version: u32,
}

#[derive(Deserialize)]
struct RegistriesSchema {
    synchronized: Vec<SynchronizedEntry>,
}

#[derive(Deserialize)]
struct SynchronizedEntry {
    versions: [u32; 2],
    registries: Vec<String>,
}

pub fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let cache = root.join(".cache");
    fs::create_dir_all(&cache)?;

    // 1. The version manifest and the target release.
    let manifest: Manifest = get_json(MANIFEST_URL)?;
    let id = flag_value(args, "--version").map_or(manifest.latest.release.clone(), String::from);
    let entry = manifest
        .versions
        .iter()
        .find(|v| v.id == id)
        .with_context(|| format!("version {id} is not in the Mojang version manifest"))?;
    let info_bytes = get_bytes(&entry.url)?;
    check_sha1(&info_bytes, &entry.sha1, &entry.url)?;
    let info: VersionInfo = serde_json::from_slice(&info_bytes)?;

    // 2. The official server jar, checked by SHA-1.
    let jar = cache.join(format!("server-{id}.jar"));
    let cached_ok = fs::read(&jar).is_ok_and(|b| sha1_hex(&b) == info.downloads.server.sha1);
    if !cached_ok {
        eprintln!("downloading {}", info.downloads.server.url);
        let bytes = get_bytes(&info.downloads.server.url)?;
        check_sha1(
            &bytes,
            &info.downloads.server.sha1,
            &info.downloads.server.url,
        )?;
        fs::write(&jar, bytes)?;
    }

    // 3. The data generator: reports and server data.
    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    check_java(&java, info.java_version.major_version)?;
    let generated = cache.join(format!("generated-{id}"));
    if generated.exists() {
        fs::remove_dir_all(&generated)?;
    }
    eprintln!("running the data generator with {java}");
    let status = Command::new(&java)
        .current_dir(&cache)
        .arg("-DbundlerMainClass=net.minecraft.data.Main")
        .arg("-jar")
        .arg(&jar)
        .args(["--reports", "--server", "--output"])
        .arg(&generated)
        .status()
        .with_context(|| format!("could not start {java}"))?;
    ensure!(status.success(), "the data generator failed with {status}");

    // 4. Copy what Loam needs.
    let out = root.join("data/vanilla").join(&id);
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    fs::create_dir_all(out.join("reports"))?;
    for report in REPORTS {
        fs::copy(
            generated.join("reports").join(report),
            out.join("reports").join(report),
        )
        .with_context(|| format!("copying report {report}"))?;
    }
    let version_json = read_zip_entry_version(&jar)?;
    let protocol = version_json["protocol_version"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .context("version.json has no protocol_version")?;
    fs::write(
        out.join("version.json"),
        serde_json::to_string_pretty(&version_json)? + "\n",
    )?;

    let synced = synchronized_registries(&root, protocol)?;
    let data = generated.join("data/minecraft");
    for registry in &synced {
        let path = strip_ns(registry);
        let src = data.join(path);
        if src.exists() {
            copy_dir(&src, &out.join("data/minecraft").join(path))?;
        }
    }
    let registries_report: BTreeMap<String, Value> =
        serde_json::from_slice(&fs::read(generated.join("reports/registries.json"))?)?;
    let tag_registries = tag_registries(&data.join("tags"))?;
    for registry in &tag_registries {
        let full = format!("minecraft:{registry}");
        if registries_report.contains_key(&full) || synced.contains(&full) {
            copy_dir(
                &data.join("tags").join(registry),
                &out.join("data/minecraft/tags").join(registry),
            )?;
        }
    }

    // The derived file the server embeds: entry order and resolved tags.
    let network = crate::extract_data::network::build(&out, &synced, &registries_report)?;
    fs::write(
        out.join("network.json"),
        serde_json::to_string_pretty(&network)? + "\n",
    )?;
    eprintln!("wrote {}", out.display());
    Ok(())
}

mod network {
    //! Builds `network.json`: the data the configuration state sends.

    use super::{BTreeMap, BTreeSet, Context, Path, Result, Value, bail, fs, strip_ns};
    use serde_json::json;

    /// For each synchronized registry: its entries in vanilla order.
    /// For each registry with tags: each tag as a sorted list of entry IDs.
    pub fn build(out: &Path, synced: &[String], report: &BTreeMap<String, Value>) -> Result<Value> {
        let data = out.join("data/minecraft");
        let mut ids: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
        let mut registries = serde_json::Map::new();
        for registry in synced {
            // Vanilla lists data pack entries from a TreeMap keyed by identifier.
            let entries = list_entries(&data.join(strip_ns(registry)))?;
            let map = entries
                .iter()
                .enumerate()
                .map(|(i, e)| Ok((e.clone(), index(i)?)))
                .collect::<Result<_>>()?;
            ids.insert(registry.clone(), map);
            registries.insert(registry.clone(), json!(entries));
        }
        for (registry, value) in report {
            let entries = value["entries"]
                .as_object()
                .context("report entry without entries")?;
            let map = entries
                .iter()
                .map(|(k, v)| {
                    let id = v["protocol_id"]
                        .as_u64()
                        .and_then(|n| u32::try_from(n).ok());
                    Ok((
                        k.clone(),
                        id.with_context(|| format!("{registry} {k}: bad protocol_id"))?,
                    ))
                })
                .collect::<Result<_>>()?;
            ids.insert(registry.clone(), map);
        }

        let mut tags = serde_json::Map::new();
        let tag_root = data.join("tags");
        for registry in super::tag_registries(&tag_root)? {
            let full = format!("minecraft:{registry}");
            let Some(registry_ids) = ids.get(&full) else {
                continue;
            };
            let files = list_entries(&tag_root.join(&registry))?;
            let mut resolved = serde_json::Map::new();
            for tag in &files {
                let mut out_ids = BTreeSet::new();
                resolve(
                    &tag_root.join(&registry),
                    tag,
                    registry_ids,
                    &mut out_ids,
                    0,
                )?;
                resolved.insert(tag.clone(), json!(out_ids));
            }
            tags.insert(full, Value::Object(resolved));
        }
        Ok(json!({ "registries": registries, "tags": tags }))
    }

    fn index(i: usize) -> Result<u32> {
        Ok(u32::try_from(i)?)
    }

    /// Lists `minecraft:<path>` for every JSON file below `dir`, sorted.
    fn list_entries(dir: &Path) -> Result<Vec<String>> {
        let mut out = Vec::new();
        if dir.exists() {
            walk(dir, dir, &mut out)?;
        }
        out.sort();
        Ok(out)
    }

    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(base, &path, out)?;
            } else if path.extension().is_some_and(|e| e == "json") {
                let rel = path.strip_prefix(base)?.with_extension("");
                let rel = rel.to_str().context("non-UTF-8 path")?.replace('\\', "/");
                out.push(format!("minecraft:{rel}"));
            }
        }
        Ok(())
    }

    fn resolve(
        dir: &Path,
        tag: &str,
        ids: &BTreeMap<String, u32>,
        out: &mut BTreeSet<u32>,
        depth: u32,
    ) -> Result<()> {
        if depth > 64 {
            bail!("tag {tag} nests too deeply");
        }
        let file = dir.join(format!("{}.json", strip_ns(tag)));
        let json: Value =
            serde_json::from_slice(&fs::read(&file).with_context(|| format!("tag {tag}"))?)?;
        for value in json["values"].as_array().context("tag without values")? {
            let (id, required) = match value {
                Value::String(s) => (s.as_str(), true),
                Value::Object(o) => (
                    o.get("id")
                        .and_then(Value::as_str)
                        .context("tag entry without id")?,
                    o.get("required").and_then(Value::as_bool).unwrap_or(true),
                ),
                _ => bail!("tag {tag}: unexpected entry {value}"),
            };
            if let Some(inner) = id.strip_prefix('#') {
                resolve(dir, inner, ids, out, depth.saturating_add(1))?;
            } else if let Some(n) = ids.get(id) {
                out.insert(*n);
            } else if required {
                bail!("tag {tag}: unknown entry {id}");
            }
        }
        Ok(())
    }
}

fn synchronized_registries(root: &Path, protocol: u32) -> Result<Vec<String>> {
    let path = root.join("schema/java/registries.toml");
    let schema: RegistriesSchema = toml::from_str(&fs::read_to_string(&path)?)?;
    schema
        .synchronized
        .into_iter()
        .find(|e| e.versions[0] <= protocol && protocol <= e.versions[1])
        .map(|e| e.registries)
        .with_context(|| format!("{} has no entry for protocol {protocol}", path.display()))
}

/// Registry paths (such as `block` or `worldgen/biome`) that have a tags directory.
fn tag_registries(tags: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    collect_tag_dirs(tags, tags, &mut out)?;
    out.sort();
    Ok(out)
}

fn collect_tag_dirs(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
    let mut subdirs = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            subdirs.push(path);
        }
    }
    let rel = dir
        .strip_prefix(base)?
        .to_str()
        .context("non-UTF-8 path")?
        .replace('\\', "/");
    // A tag registry is `worldgen/<name>` or a top-level directory; nested
    // directories inside it are tag paths such as `block/mineable`.
    let depth = rel.split('/').filter(|s| !s.is_empty()).count();
    let is_registry = depth == 1 && rel != "worldgen" || depth == 2 && rel.starts_with("worldgen/");
    if is_registry {
        out.push(rel);
        return Ok(());
    }
    for sub in subdirs {
        collect_tag_dirs(base, &sub, out)?;
    }
    Ok(())
}

fn strip_ns(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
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

fn check_java(java: &str, required: u32) -> Result<()> {
    let output = Command::new(java)
        .arg("-version")
        .output()
        .with_context(|| format!("could not run {java}; install Java {required} or pass --java"))?;
    let text = String::from_utf8_lossy(&output.stderr);
    let major = text
        .split('"')
        .nth(1)
        .and_then(|v| v.split('.').next())
        .and_then(|v| v.parse::<u32>().ok())
        .with_context(|| format!("could not read the version of {java}: {text}"))?;
    ensure!(
        major >= required,
        "the data generator needs Java {required}, but {java} is Java {major}"
    );
    Ok(())
}

/// Reads `version.json` from the outer server jar with the `jar` tool's
/// zip reader. ponytail: shells out to `unzip`-free Java instead of adding a zip
/// crate; upgrade to the `zip` crate if this task grows.
fn read_zip_entry_version(jar: &Path) -> Result<Value> {
    let dir = jar.with_extension("version");
    fs::create_dir_all(&dir)?;
    let status = Command::new("jar")
        .current_dir(&dir)
        .arg("xf")
        .arg(jar)
        .arg("version.json")
        .status()
        .context("could not run `jar` (part of the JDK)")?;
    ensure!(status.success(), "`jar xf` failed with {status}");
    let value = serde_json::from_slice(&fs::read(dir.join("version.json"))?)?;
    Ok(value)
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
