//! The log of the binary: every line goes to the console and, when `log.dir`
//! names a directory, to files that rotate, both behind the one redaction
//! module ([ADR i0428](../../../docs/adr/i0428-log-files-that-rotate.md)).

use std::collections::BTreeMap;
use std::io::IsTerminal as _;

use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

use crate::config::{LogColor, LogLevel, LogSettings};
use crate::instance::redact::Redacted;

mod file;
mod levels;
pub(crate) mod logfmt;

use file::LogFiles;
use logfmt::Logfmt;

/// Whether standard output gets colours. A pipe or a file gets none unless the
/// admin asks, since the codes would be part of the values.
fn coloured(color: LogColor) -> bool {
    match color {
        LogColor::Always => true,
        LogColor::Never => false,
        LogColor::Auto => {
            let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
            let dumb = std::env::var_os("TERM").is_some_and(|t| t == "dumb");
            std::io::stdout().is_terminal() && !set("NO_COLOR") && !dumb
        }
    }
}

/// Starts the log of this process. `plugins` holds the `log-level` of each
/// plugin that has one. A directory that cannot be written costs the files,
/// not the instance.
pub fn init<W>(settings: &LogSettings, plugins: &BTreeMap<String, LogLevel>, console: W)
where
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    let env = std::env::var("RUST_LOG").ok();
    let (filter, bad_env) = levels::Levels::new(settings.level, env.as_deref(), plugins);
    let files = settings
        .dir
        .as_deref()
        .map(|dir| LogFiles::open(dir, settings.max_size, settings.max_files));
    let (files, failed) = match files {
        Some(Ok(files)) => (Some(files), None),
        Some(Err(e)) => (None, Some(e)),
        None => (None, None),
    };
    let addresses = settings.player_addresses;
    tracing_subscriber::registry()
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .event_format(Logfmt)
                .with_ansi(coloured(settings.color))
                .with_writer(Redacted {
                    to: console,
                    addresses,
                }),
        )
        .with(files.map(|to| {
            tracing_subscriber::fmt::layer()
                .event_format(Logfmt)
                .with_ansi(false)
                .with_writer(Redacted { to, addresses })
        }))
        .init();
    if addresses {
        tracing::warn!("log.player-addresses is on: the log shows the addresses of players");
    }
    if let Some(e) = failed {
        tracing::warn!(
            exception.message = %e,
            "no log files are written: `log.dir` cannot be used"
        );
    }
    if bad_env {
        tracing::warn!("RUST_LOG is not a list of `target=level`; `log.level` is used");
    }
}
