//! `cargo xtask reference-upgrades`: record worlds of old vanilla versions and
//! vanilla's upgrade of them into
//! `data/vanilla/<version>/reference/upgrade/<old-version>/`.
//!
//! For each old version the old server generates a few chunks and console
//! commands place a fixture of blocks that upgrades have to change. The world
//! is `input`. The current server upgrades a copy with `--forceUpgrade`
//! (`forced`), then loads and saves the chunks (`expected`). Last it generates
//! new chunks around that world (`blended`), which vanilla blends with it.
//! Nothing it writes is committed (ADR 0012).

mod blend;
mod fixture;
mod java;
mod record;
mod session;
mod upgrade;
mod world;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::extract_data::mojang;
use crate::reference::{data_format, target_version};
use crate::{flag_value, workspace_root};

/// The old versions, besides the release before the current one.
const OLD_VERSIONS: [&str; 4] = ["1.18.2", "1.19.4", "1.20.6", "1.21.1"];

/// A server jar and a Java that runs it.
struct Release {
    version: String,
    jar: PathBuf,
    java: String,
}

/// Downloads the server of `version` (unless cached) and finds its Java.
fn release(cache: &Path, version: &str, java: Option<&str>) -> Result<Release> {
    let (version, info) = mojang::find_release(Some(version))?;
    let jar = cache.join(format!("server-{version}.jar"));
    let server = &info.downloads.server;
    mojang::download_checked(&server.url, &server.sha1, &jar)?;
    let java = java::find(info.java_version.major_version, java)?;
    Ok(Release { version, jar, java })
}

pub fn run(args: &[String]) -> Result<()> {
    if !args.iter().any(|a| a == "--accept-eula") {
        bail!(
            "the vanilla server needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
             pass --accept-eula to accept it"
        );
    }
    let root = workspace_root();
    let cache = root.join(".cache");
    std::fs::create_dir_all(&cache)?;
    let java = flag_value(args, "--java");
    let current = release(&cache, &target_version(&root)?, java)
        .context("the current version, which does every upgrade")?;
    let vanilla = root.join("data/vanilla").join(&current.version);
    let pack = blend::Pack {
        data: vanilla.join("data"),
        format: data_format(&vanilla)?,
    };
    let versions = match flag_value(args, "--version") {
        Some(v) => vec![v.to_owned()],
        None => OLD_VERSIONS
            .into_iter()
            .map(str::to_owned)
            .chain([mojang::previous_release(&current.version)?])
            .collect(),
    };
    let out = vanilla.join("reference/upgrade");
    let mut failed = Vec::new();
    for version in &versions {
        let result = release(&cache, version, java).and_then(|old| {
            record::one(
                &old,
                &current,
                &cache.join("upgrade").join(version),
                &out.join(version),
                &pack,
            )
        });
        if let Err(error) = result {
            eprintln!("{version}: {error:#}");
            failed.push(version.as_str());
        }
    }
    if !failed.is_empty() {
        bail!("not recorded: {}", failed.join(", "));
    }
    Ok(())
}
