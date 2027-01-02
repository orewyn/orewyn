//! The log of the binary: every line goes to the console and, when `log.dir`
//! names a directory, to files that rotate, both behind the one redaction
//! module ([ADR-0331](../../../docs/adr/ADR-0331-log-files-that-rotate.md)).

use std::collections::BTreeMap;
use std::io::IsTerminal as _;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use opentelemetry_sdk::trace::SdkTracer;
use tracing::Subscriber;
use tracing_subscriber::Layer;
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt as _;

use crate::config::{LogColor, LogLevel, LogSettings};
use crate::instance::otlp::Export;
use crate::instance::redact::Redacted;

mod file;
pub(crate) mod follow;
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

/// Hands our own spans to `tracer`. A dependency's spans have names that the
/// reference does not list.
fn spans<S>(tracer: SdkTracer) -> impl Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    tracing_opentelemetry::layer()
        .with_tracer(tracer)
        .with_level(false)
        .with_location(false)
        .with_target(false)
        .with_threads(false)
        .with_tracked_inactivity(false)
        .with_filter(filter_fn(|meta| {
            meta.is_span() && meta.target().starts_with("orewyn")
        }))
}

/// The levels of the log of this process, once [`init`] has started it.
static LEVELS: OnceLock<levels::Levels> = OnceLock::new();

/// `log.player-addresses` of the running log, for the lines that followers get.
static ADDRESSES: AtomicBool = AtomicBool::new(false);

/// Gives the running log new levels. `None` when [`init`] did not start it, and `false`
/// when `RUST_LOG` wins over `level`.
pub(crate) fn change(level: LogLevel, plugins: &BTreeMap<String, LogLevel>) -> Option<bool> {
    LEVELS.get().map(|levels| levels.change(level, plugins))
}

/// Starts the log of this process. `plugins` holds the `log-level` of each
/// plugin that has one. A directory that cannot be written costs the files,
/// not the instance.
///
/// `export` takes the lines and the spans that go to a collector.
pub fn init<W>(
    settings: &LogSettings,
    plugins: &BTreeMap<String, LogLevel>,
    export: &Export,
    console: W,
) where
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    let env = std::env::var("RUST_LOG").ok();
    let (levels, bad_env) = levels::Levels::new(settings.level, env.as_deref(), plugins);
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
    // A second start fails below, so the first levels are those in use.
    let _ = LEVELS.set(levels.clone());
    ADDRESSES.store(addresses, Ordering::Relaxed);
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .event_format(Logfmt)
                .with_ansi(coloured(settings.color))
                .with_writer(Redacted {
                    to: console,
                    addresses,
                })
                .with_filter(levels.clone()),
        )
        .with(files.map(|to| {
            tracing_subscriber::fmt::layer()
                .event_format(Logfmt)
                .with_ansi(false)
                .with_writer(Redacted { to, addresses })
                .with_filter(levels.clone())
        }))
        .with(
            export
                .records()
                .map(|records| records.with_filter(levels.to_collector())),
        )
        .with(export.tracer().map(spans))
        .with(follow::Feed.with_filter(levels))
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
