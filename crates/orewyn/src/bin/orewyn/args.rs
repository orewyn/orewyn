//! The command line.

use std::path::PathBuf;

use anyhow::{Context as _, bail};

/// What the command line asks for.
pub(crate) struct Args {
    pub(crate) config: Option<PathBuf>,
    pub(crate) check_plugins: bool,
    pub(crate) metrics_out: Option<PathBuf>,
    pub(crate) record: Option<PathBuf>,
    pub(crate) replay: Option<PathBuf>,
    pub(crate) full: bool,
    pub(crate) upgrade: Option<String>,
    pub(crate) restore: Option<String>,
}

/// `--config <file>`, `--check-plugins` and `--metrics-out <file>`.
pub(crate) fn parse_args() -> anyhow::Result<Args> {
    let mut args = std::env::args().skip(1);
    let mut out = Args {
        config: None,
        check_plugins: false,
        metrics_out: None,
        record: None,
        replay: None,
        full: false,
        upgrade: None,
        restore: None,
    };
    let mut upgrade = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => {
                out.config = Some(PathBuf::from(args.next().context("--config needs a file")?));
            }
            "--check-plugins" => out.check_plugins = true,
            "--metrics-out" => {
                out.metrics_out = Some(PathBuf::from(
                    args.next().context("--metrics-out needs a file")?,
                ));
            }
            "--record" => {
                out.record = Some(PathBuf::from(args.next().context("--record needs a file")?));
            }
            "replay" => {
                out.replay = Some(PathBuf::from(args.next().context("replay needs a file")?));
            }
            "--full" => out.full = true,
            "upgrade" => upgrade = true,
            "restore" => {
                out.restore = Some(args.next().context("restore needs the name of a backup")?);
            }
            "--world" if upgrade => {
                out.upgrade = Some(args.next().context("--world needs a world ID")?);
            }
            _ => bail!(
                "usage: orewyn [--config <file>] [--check-plugins] [--metrics-out <file>] [--record <file>]\n       orewyn replay <file> [--config <file>] [--full]\n       orewyn upgrade [--config <file>] --world <id>\n       orewyn restore <backup> [--config <file>]\n       orewyn import <vanilla server folder> [--config <file>]"
            ),
        }
    }
    if upgrade && out.upgrade.is_none() {
        bail!("upgrade needs --world <id>");
    }
    Ok(out)
}
