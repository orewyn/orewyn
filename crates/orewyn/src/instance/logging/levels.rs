//! Which lines are written: `log.level` or `RUST_LOG` for the instance, and
//! `log-level` for the own lines of a plugin.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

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

/// The levels as they are now.
struct Set {
    instance: Targets,
    plugins: BTreeMap<String, LevelFilter>,
}

impl Set {
    fn new(instance: Targets, plugins: &BTreeMap<String, LogLevel>) -> Self {
        let plugins = plugins
            .iter()
            .map(|(id, level)| (id.clone(), filter(*level)))
            .collect();
        Self { instance, plugins }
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
}

/// The filter of every output. It takes log lines and no spans.
#[derive(Clone)]
pub(super) struct Levels {
    /// Shared by the outputs, so that one change reaches them all.
    set: Arc<RwLock<Set>>,
    /// Whether `RUST_LOG` sets the level of the instance, which `log.level` then does not.
    from_env: bool,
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
        let (instance, from_env) = match parsed {
            Some(Ok(targets)) => (targets, true),
            _ => (Targets::new().with_default(filter(level)), false),
        };
        let levels = Self {
            set: Arc::new(RwLock::new(Set::new(instance, plugins))),
            from_env,
            carriers: true,
        };
        (levels, bad_env)
    }

    /// Takes new levels. Says whether `level` holds, which it does not under `RUST_LOG`.
    pub(super) fn change(&self, level: LogLevel, plugins: &BTreeMap<String, LogLevel>) -> bool {
        {
            let mut set = self.set.write().unwrap_or_else(PoisonError::into_inner);
            let instance = if self.from_env {
                set.instance.clone()
            } else {
                Targets::new().with_default(filter(level))
            };
            *set = Set::new(instance, plugins);
        }
        // What each line was told at its first use is asked again.
        tracing::callsite::rebuild_interest_cache();
        !self.from_env
    }

    /// The same levels for the output that goes to the collector. A line
    /// about a push would cause the next push, and so on for ever.
    pub(super) fn to_collector(&self) -> Self {
        Self {
            carriers: false,
            ..self.clone()
        }
    }

    fn set(&self) -> std::sync::RwLockReadGuard<'_, Set> {
        self.set.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn instance_takes(&self, meta: &Metadata<'_>) -> bool {
        let carrier = || CARRIERS.iter().any(|c| meta.target().starts_with(c));
        meta.is_event()
            && self
                .set()
                .instance
                .would_enable(meta.target(), meta.level())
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
        let own = self.set().of_plugin(&plugin.0);
        match own {
            Some(level) => *meta.level() <= level,
            None => self.instance_takes(meta),
        }
    }

    fn max_level_hint(&self) -> Option<LevelFilter> {
        let set = self.set();
        let instance = set.instance.iter().map(|(_, level)| level);
        instance
            .chain(set.instance.default_level())
            .chain(set.plugins.values().copied())
            .max()
    }
}

#[cfg(test)]
pub(super) mod tests;
