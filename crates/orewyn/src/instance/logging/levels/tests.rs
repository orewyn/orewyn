use std::sync::Mutex;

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
