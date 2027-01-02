//! The command line.

use std::path::PathBuf;

use anyhow::{Context as _, bail};
use orewyn::instance::Parts;

/// What the command line asks for.
#[derive(Default)]
pub(crate) struct Args {
    pub(crate) config: Option<PathBuf>,
    pub(crate) check_plugins: bool,
    pub(crate) compile: bool,
    pub(crate) metrics_out: Option<PathBuf>,
    pub(crate) record: Option<PathBuf>,
    pub(crate) replay: Option<PathBuf>,
    pub(crate) full: bool,
    pub(crate) upgrade: Option<String>,
    pub(crate) restore: Option<String>,
    pub(crate) parts: Parts,
}

/// `--config <file>`, `--check-plugins` and `--metrics-out <file>`.
pub(crate) fn parse_args() -> anyhow::Result<Args> {
    let mut args = std::env::args().skip(1);
    let mut out = Args::default();
    let mut upgrade = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => out.config = Some(file(&mut args, "--config needs a file")?),
            "--check-plugins" => out.check_plugins = true,
            "--metrics-out" => {
                out.metrics_out = Some(file(&mut args, "--metrics-out needs a file")?);
            }
            "--record" => out.record = Some(file(&mut args, "--record needs a file")?),
            "replay" => out.replay = Some(file(&mut args, "replay needs a file")?),
            "--full" => out.full = true,
            "upgrade" => upgrade = true,
            "compile" => out.compile = true,
            "restore" => {
                out.restore = Some(args.next().context("restore needs the name of a backup")?);
            }
            "--world" if upgrade => {
                out.upgrade = Some(args.next().context("--world needs a world ID")?);
            }
            "--world" if out.restore.is_some() => {
                let id = args.next().context("--world needs a world ID")?;
                out.parts.worlds.push(id);
            }
            "--saved-worlds" if out.restore.is_some() => out.parts.saved_worlds = true,
            "--database" if out.restore.is_some() => out.parts.database = true,
            _ => bail!(
                "usage: orewyn [--config <file>] [--check-plugins] [--metrics-out <file>] [--record <file>]\n       orewyn replay <file> [--config <file>] [--full]\n       orewyn upgrade [--config <file>] --world <id>\n       orewyn compile [--config <file>]\n       orewyn restore <backup> [--config <file>] [--world <id>]... [--saved-worlds] [--database]\n       orewyn import <vanilla server folder> [--config <file>]\n       orewyn extract-data [--config <file>] [--java <path>] [--accept-eula]"
            ),
        }
    }
    if upgrade && out.upgrade.is_none() {
        bail!("upgrade needs --world <id>");
    }
    Ok(out)
}

/// The file that follows a flag.
fn file(args: &mut impl Iterator<Item = String>, missing: &'static str) -> anyhow::Result<PathBuf> {
    args.next().map(PathBuf::from).context(missing)
}
