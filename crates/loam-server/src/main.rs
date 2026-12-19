//! The Loam binary: reads the config, runs one instance, and shuts down
//! gracefully on SIGINT or SIGTERM.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use loam_config::Config;
use loam_server::Instance;
use tracing_subscriber::EnvFilter;

const DEFAULT_CONFIG: &str = "loam.toml";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    let config = load_config(config_path()?)?;
    let instance = Instance::start(&config).await?;
    wait_for_signal().await?;
    instance.shutdown().await;
    Ok(())
}

/// The `--config` argument, if given.
fn config_path() -> anyhow::Result<Option<PathBuf>> {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next(), args.next()) {
        (None, _, _) => Ok(None),
        (Some("--config"), Some(path), None) => Ok(Some(PathBuf::from(path))),
        _ => bail!("usage: loam-server [--config <file>]"),
    }
}

/// Reads the named file, or `loam.toml` if it exists, or the defaults.
fn load_config(path: Option<PathBuf>) -> anyhow::Result<Config> {
    let path = match path {
        Some(path) => path,
        None if Path::new(DEFAULT_CONFIG).exists() => PathBuf::from(DEFAULT_CONFIG),
        None => {
            tracing::info!("no {DEFAULT_CONFIG}; using the defaults");
            return Ok(Config::default());
        }
    };
    Config::load(&path).with_context(|| format!("loading {}", path.display()))
}

#[cfg(unix)]
async fn wait_for_signal() -> anyhow::Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate())?;
    tokio::select! {
        r = tokio::signal::ctrl_c() => r?,
        _ = term.recv() => {}
    }
    Ok(())
}

#[cfg(not(unix))]
async fn wait_for_signal() -> anyhow::Result<()> {
    tokio::signal::ctrl_c().await?;
    Ok(())
}
