//! Which lines are written: `log.level` or `RUST_LOG` for the instance, and
//! `log-level` for the own lines of a plugin.

use std::collections::BTreeMap;
use std::fmt;

use tracing::field::{Field, Visit};
use tracing::level_filters::LevelFilter;
use tracing::subscriber::Interest;
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::{Context, Filter};

use crate::config::LogLevel;
use crate::plugin::logs::TARGET;

/// The attribute that names the plugin of a line.
const PLUGIN: &str = "plugin.id";

/// The crates that carry telemetry to the collector.
const CARRIERS: [&str; 7] = [
    "h2",
    "hyper",
    "opentelemetry",
    "reqwest",
    "rustls",
    "tonic",
    "tower",
];

/// The filter of every output. It takes log lines and no spans.
#[derive(Clone)]
pub(super) struct Levels {
    instance: Targets,
    plugins: BTreeMap<String, LevelFilter>,
    /// Whether the lines of [`CARRIERS`] are taken.
    carriers: bool,
}

impl Levels {
    /// The flag says that `env`, the value of `RUST_LOG`, could not be read.
    pub(super) fn new(
        level: LogLevel,
        env: Option<&str>,
        plugins: &BTreeMap<String, LogLevel>,
    ) -> (Self, bool) {
        let parsed = env.map(str::parse::<Targets>);
        let bad_env = matches!(parsed, Some(Err(_)));
        let instance = match parsed {
            Some(Ok(targets)) => targets,
            _ => Targets::new().with_default(filter(level)),
        };
        let plugins = plugins
            .iter()
            .map(|(id, level)| (id.clone(), filter(*level)))
            .collect();
        let levels = Self {
            instance,
            plugins,
            carriers: true,
        };
        (levels, bad_env)
    }

    /// The same levels for the output that goes to the collector. A line
    /// about a push would cause the next push, and so on for ever.
    pub(super) fn to_collector(&self) -> Self {
        Self {
            carriers: false,
            ..self.clone()
        }
    }

    /// The level of `plugin`: its own, else that of the nearest ID above it.
    fn of_plugin(&self, plugin: &str) -> Option<LevelFilter> {
        let mut id = plugin;
        loop {
            if let Some(level) = self.plugins.get(id) {
                return Some(*level);
            }
            id = id.rsplit_once('/')?.0;
        }
    }

    fn instance_takes(&self, meta: &Metadata<'_>) -> bool {
        let carrier = || CARRIERS.iter().any(|c| meta.target().starts_with(c));
        meta.is_event()
            && self.instance.would_enable(meta.target(), meta.level())
            && (self.carriers || !carrier())
    }
}

fn filter(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Off => LevelFilter::OFF,
        LogLevel::Error => LevelFilter::ERROR,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Debug => LevelFilter::DEBUG,
        LogLevel::Trace => LevelFilter::TRACE,
    }
}

/// The plugin that a line names.
#[derive(Default)]
struct PluginField(String);

impl Visit for PluginField {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == PLUGIN {
            self.0 = format!("{value:?}");
        }
    }
}

impl<S: Subscriber> Filter<S> for Levels {
    fn callsite_enabled(&self, meta: &'static Metadata<'static>) -> Interest {
        // A plugin's line is decided by which plugin wrote it.
        if meta.target() == TARGET {
            Interest::sometimes()
        } else if self.instance_takes(meta) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn enabled(&self, meta: &Metadata<'_>, _: &Context<'_, S>) -> bool {
        meta.target() == TARGET || self.instance_takes(meta)
    }

    fn event_enabled(&self, event: &Event<'_>, _: &Context<'_, S>) -> bool {
        let meta = event.metadata();
        if meta.target() != TARGET {
            return true;
        }
        let mut plugin = PluginField::default();
        event.record(&mut plugin);
        match self.of_plugin(&plugin.0) {
            Some(level) => *meta.level() <= level,
            None => self.instance_takes(meta),
        }
    }

    fn max_level_hint(&self) -> Option<LevelFilter> {
        let instance = self.instance.iter().map(|(_, level)| level);
        instance
            .chain(self.instance.default_level())
            .chain(self.plugins.values().copied())
            .max()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::{Arc, Mutex, PoisonError};

    use tracing_subscriber::Layer as _;
    use tracing_subscriber::layer::SubscriberExt as _;

    use super::*;
    use crate::plugin::logs::line;

    /// An output that keeps what is written.
    #[derive(Clone, Default)]
    pub(in crate::instance::logging) struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Sink {
        pub(in crate::instance::logging) fn text(&self) -> String {
            let bytes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            String::from_utf8_lossy(&bytes).into_owned()
        }
    }

    impl std::io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            all.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn written(env: Option<&str>) -> String {
        let plugins = BTreeMap::from([
            ("a:quiet".to_owned(), LogLevel::Warn),
            ("a:loud".to_owned(), LogLevel::Debug),
        ]);
        let (levels, _) = Levels::new(LogLevel::Info, env, &plugins);
        let sink = Sink::default();
        let to = sink.clone();
        let subscriber = tracing_subscriber::registry().with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(move || to.clone())
                .with_filter(levels),
        );
        tracing::subscriber::with_default(subscriber, || {
            line("a:quiet", 2, "quiet-info");
            line("a:quiet/child", 2, "child-info");
            line("a:quiet", 3, "quiet-warn");
            line("a:loud", 1, "loud-debug");
            line("a:other", 1, "other-debug");
            line("a:other", 2, "other-info");
            tracing::debug!("own-debug");
            tracing::info!("own-info");
        });
        sink.text()
    }

    #[test]
    fn a_plugin_has_its_level_and_the_rest_the_instance_level() {
        let log = written(None);
        for gone in ["quiet-info", "child-info", "other-debug", "own-debug"] {
            assert!(!log.contains(gone), "{gone}: {log}");
        }
        for kept in ["quiet-warn", "loud-debug", "other-info", "own-info"] {
            assert!(log.contains(kept), "{kept}: {log}");
        }
    }

    #[test]
    fn rust_log_wins_over_the_instance_level_and_not_over_a_plugin() {
        let log = written(Some("debug"));
        assert!(
            log.contains("own-debug") && log.contains("other-debug"),
            "{log}"
        );
        assert!(!log.contains("quiet-info"), "{log}");
    }
}
