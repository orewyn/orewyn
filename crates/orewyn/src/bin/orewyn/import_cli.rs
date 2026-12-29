//! `orewyn import`: a config, the four lists and `eula.txt` from a vanilla server
//! folder, which is only read.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};

/// The files that are copied next to the config as they are.
const COPIED: [&str; 5] = [
    "ops.json",
    "whitelist.json",
    "banned-players.json",
    "banned-ips.json",
    "eula.txt",
];

const USAGE: &str = "usage: orewyn import <vanilla server folder> [--config <file>]";

pub(crate) fn run(mut words: impl Iterator<Item = String>) -> anyhow::Result<()> {
    let server = words.next().context(USAGE)?;
    let target = match (words.next().as_deref(), words.next(), words.next()) {
        (None, ..) => PathBuf::from(super::DEFAULT_CONFIG),
        (Some("--config"), Some(file), None) => PathBuf::from(file),
        _ => bail!(USAGE),
    };
    let server = std::fs::canonicalize(&server).with_context(|| format!("opening {server}"))?;
    let properties = server.join("server.properties");
    let text = std::fs::read_to_string(&properties)
        .with_context(|| format!("reading {}", properties.display()))?;
    let dir = match target.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(dir) => dir.to_owned(),
        None => PathBuf::from("."),
    };
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    if std::fs::canonicalize(&dir)?.starts_with(&server) {
        bail!("write the config outside the vanilla server folder, which stays as it is");
    }
    let imported = orewyn::config::import(&server, &text)?;
    let files = copies(&server, &dir);
    // Nothing is written when any file is in the way.
    for path in files.iter().map(|(_, to)| to).chain([&target]) {
        if path.exists() {
            bail!("{} exists already; nothing was written", path.display());
        }
    }
    for (from, to) in &files {
        std::fs::copy(from, to).with_context(|| format!("copying {}", from.display()))?;
    }
    orewyn::config::write_private(&target, &imported.config)
        .with_context(|| format!("writing {}", target.display()))?;
    report(&target, &imported.not_carried);
    Ok(())
}

/// The files to copy that the server has, each with where its copy goes.
fn copies(server: &Path, dir: &Path) -> Vec<(PathBuf, PathBuf)> {
    COPIED
        .iter()
        .map(|name| (server.join(name), dir.join(name)))
        .filter(|(from, _)| from.is_file())
        .collect()
}

#[allow(
    clippy::print_stdout,
    reason = "the report is the output of this command"
)]
fn report(target: &Path, not_carried: &[(String, String)]) {
    println!("wrote {}", target.display());
    println!("the worlds stay where they are; Orewyn saves into them, so copy them first");
    if !not_carried.is_empty() {
        println!("not carried over, or carried with a change:");
    }
    for (name, why) in not_carried {
        println!("  {name}: {why}");
    }
}
