//! An instance that reloads: a config file on disk, a plugin directory that
//! the test changes while the instance runs, and short polling.

use crate::common::clock::count_ticks;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use super::building::providers;
use super::plugins::{self, Dir};

/// The reload settings of a test: fast polling, so a reload shows within a fraction of a
/// second, and the longest budget that the config allows. A busy machine can take over the
/// default 25 ms, and the reload then rolls back, which fails a test about something else.
pub const FAST: &str = "[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\nbudget-ms = 49\n";

/// A liveness bound, not a speed check: compiling a new package takes long on a busy machine.
const RELOAD_BOUND: Duration = Duration::from_mins(1);

/// A running instance, its directory and its config file.
pub struct Running {
    /// The plugin directory and the toggles of the config.
    pub dir: Dir,
    /// The instance.
    pub instance: Instance,
    config: PathBuf,
    extra: String,
}

/// Starts an instance with `[plugin-reload]` polling every 25 ms and with
/// [`HARD_DEADLINE`](plugins::HARD_DEADLINE): the 20 ms of an instance is wall-clock time, and on
/// a busy machine a ping over it gets the default answer. `extra`
/// is more config text, such as a changed `[plugin-reload]` table (then it
/// must set the polling too: pass it instead of [`FAST`]).
pub async fn start(dir: Dir, extra: &str) -> Running {
    start_on(dir, extra, "").await
}

/// Like [`start`], and `ground` names the flat ground of the `test:flat` generator.
pub async fn start_on(dir: Dir, extra: &str, ground: &str) -> Running {
    let extra = if extra.contains("[plugin-reload]") {
        extra.to_owned()
    } else {
        format!("{FAST}{extra}")
    };
    let config = dir.path.join("orewyn.toml");
    std::fs::write(&config, plugins::config_text(&dir, &extra)).unwrap();
    let mut config_file = Config::load(&config).expect("test config is valid");
    if !extra.contains("hard-deadline-ms") {
        // The hang deadline stays: the reload tests of a restore that is slow or never returns use it.
        config_file.plugin_limits.hard_deadline = plugins::HARD_DEADLINE;
    }
    let instance = if ground.is_empty() {
        Instance::start(&config_file).await.inspect(count_ticks)
    } else {
        Instance::start_full(&config_file, Vec::new(), None, &providers(ground))
            .await
            .inspect(count_ticks)
    }
    .expect("instance starts");
    Running {
        dir,
        instance,
        config,
        extra,
    }
}

impl Running {
    /// Writes a package of the plugin directory again with an empty custom section at its
    /// end: new bytes, so the instance reloads it.
    pub fn touch_package(&self, name: &str) {
        let path = self.dir.path.join(format!("{name}.wasm"));
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.extend_from_slice(&[0, 2, 1, b'x']);
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes).unwrap();
        std::fs::rename(&tmp, &path).unwrap();
    }

    /// Writes the config again from the toggles of `dir`, as an admin editing the file.
    pub fn save_config(&self) {
        self.write_config(&plugins::config_text(&self.dir, &self.extra));
    }

    /// Replaces the text of the config file.
    pub fn write_config(&self, text: &str) {
        let tmp = self.config.with_extension("tmp");
        std::fs::write(&tmp, text).unwrap();
        std::fs::rename(&tmp, &self.config).unwrap();
    }

    /// The description of the server list entry, as text.
    pub async fn motd(&self) -> String {
        let mut client = TestClient::connect(self.instance.local_addr())
            .await
            .unwrap();
        client.status().await.unwrap()["description"].to_string()
    }

    /// Pings until the description contains `text`.
    ///
    /// # Panics
    ///
    /// If it does not show within a minute, with the last description.
    pub async fn wait_for(&self, text: &str) {
        let until = Instant::now() + RELOAD_BOUND;
        let mut last = String::new();
        while Instant::now() < until {
            last = self.motd().await;
            if last.contains(text) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        let log: Vec<String> = super::logs::lines()
            .into_iter()
            .filter(|l| l.contains("reload") || l.contains("ERROR") || l.contains("WARN"))
            .collect();
        panic!(
            "the server list never showed {text:?}; the last was {last}; the log:\n{}",
            log.join("\n")
        );
    }

    /// Waits until a log line holds every part.
    ///
    /// # Panics
    ///
    /// If none does within a minute.
    pub async fn wait_for_log(&self, parts: &[&str]) {
        let until = Instant::now() + RELOAD_BOUND;
        while Instant::now() < until {
            if super::logs::has_line(parts) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        panic!(
            "no log line with {parts:?}; the log:\n{}",
            super::logs::lines().join("\n")
        );
    }

    /// Waits for the reload of plugin `id` that began after the first `from` log lines, and
    /// says whether it was applied. A reload over its budget is rolled back, and then the
    /// same files are tried again only when they are written again.
    ///
    /// # Panics
    ///
    /// If the reload neither applies nor rolls back within ten seconds.
    pub async fn reload_applied(&self, from: usize, id: &str) -> bool {
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            let lines = super::logs::lines();
            let new = lines.get(from..).unwrap_or_default();
            let about = |what: &str| new.iter().any(|l| l.contains(what) && l.contains(id));
            if about("reload applied") {
                return true;
            }
            if about("rolled back") {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        panic!(
            "the reload of {id} did not end; the log:\n{}",
            super::logs::lines().join("\n")
        );
    }

    /// Stops the instance.
    pub async fn shutdown(self) {
        self.instance.shutdown().await;
    }
}
