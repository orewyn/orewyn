//! The client, its libraries and its assets, from Mojang, each checked by SHA-1, kept in
//! `.cache/client/`. Sounds are left out: the check is silent.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;

use crate::extract_data::mojang;

const ASSETS_URL: &str = "https://resources.download.minecraft.net";
/// Downloads at once: the assets are thousands of small files.
const PARALLEL: usize = 16;

/// What a launch needs from the downloads.
pub struct Client {
    pub classpath: Vec<PathBuf>,
    pub main_class: String,
    pub assets: PathBuf,
    pub asset_index: String,
    pub java_major: u32,
}

/// A file to fetch: where from, its SHA-1 and where to.
struct File {
    url: String,
    sha1: String,
    path: PathBuf,
}

pub fn fetch(cache: &Path, version: &str) -> Result<Client> {
    let (_, info) = mojang::find_release(Some(version))?;
    let meta = mojang::version_json(version)?;
    let dir = cache.join("client");
    let jar = dir.join(format!("client-{version}.jar"));
    let client = &meta["downloads"]["client"];
    let mut files = vec![file(client, jar.clone())?];
    let mut classpath = vec![jar];
    for library in meta["libraries"].as_array().context("no libraries")? {
        let artifact = &library["downloads"]["artifact"];
        if artifact.is_null() || !on_linux(library) {
            continue;
        }
        let path = dir.join("libraries").join(text(artifact, "path")?);
        classpath.push(path.clone());
        files.push(file(artifact, path)?);
    }
    let assets = dir.join("assets");
    let asset_index = text(&meta["assetIndex"], "id")?.to_owned();
    let index_path = assets.join(format!("indexes/{asset_index}.json"));
    fetch_all(&[file(&meta["assetIndex"], index_path.clone())?])?;
    let index: Value = serde_json::from_slice(&fs::read(&index_path)?)?;
    for (name, object) in index["objects"].as_object().context("no asset objects")? {
        if Path::new(name).extension().is_some_and(|e| e == "ogg") {
            continue;
        }
        let hash = text(object, "hash")?;
        let prefix = hash.get(..2).context("short asset hash")?;
        files.push(File {
            url: format!("{ASSETS_URL}/{prefix}/{hash}"),
            sha1: hash.to_owned(),
            path: assets.join("objects").join(prefix).join(hash),
        });
    }
    fetch_all(&files)?;
    Ok(Client {
        classpath,
        main_class: text(&meta, "mainClass")?.to_owned(),
        assets,
        asset_index,
        java_major: info.java_version.major_version,
    })
}

/// Whether the library's rules allow it on Linux x86-64. A library without rules always is.
fn on_linux(library: &Value) -> bool {
    let Some(rules) = library["rules"].as_array() else {
        return true;
    };
    rules.iter().fold(false, |allowed, rule| {
        let os = &rule["os"];
        let applies = os.is_null()
            || (os["name"].as_str().is_none_or(|n| n == "linux")
                && os["arch"].as_str().is_none_or(|a| a == "x86_64"));
        if applies {
            rule["action"] == "allow"
        } else {
            allowed
        }
    })
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key]
        .as_str()
        .with_context(|| format!("the version file has no {key}"))
}

fn file(download: &Value, path: PathBuf) -> Result<File> {
    Ok(File {
        url: text(download, "url")?.to_owned(),
        sha1: text(download, "sha1")?.to_owned(),
        path,
    })
}

#[allow(
    clippy::needless_collect,
    reason = "every download thread starts before the first is joined"
)]
fn fetch_all(files: &[File]) -> Result<()> {
    let size = files.len().div_ceil(PARALLEL).max(1);
    std::thread::scope(|scope| {
        let workers: Vec<_> = files
            .chunks(size)
            .map(|chunk| {
                scope.spawn(move || {
                    chunk.iter().try_for_each(|file| {
                        if let Some(parent) = file.path.parent() {
                            fs::create_dir_all(parent)?;
                        }
                        mojang::download_checked(&file.url, &file.sha1, &file.path)
                    })
                })
            })
            .collect();
        workers.into_iter().try_for_each(|worker| {
            worker
                .join()
                .map_err(|_| anyhow::anyhow!("a download thread failed"))?
        })
    })
}
