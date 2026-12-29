//! Test plugins: the built components, staged in a directory with manifests.

#![allow(clippy::format_push_string, reason = "test setup fails loudly")]

use crate::common::clock::count_ticks;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::plugin::host::NativePlugin;

pub(super) static NEXT: AtomicU32 = AtomicU32::new(0);

/// A directory of packages that is removed when the test ends, not before: an
/// instance that started from it keeps it, or its reload watcher would see the
/// packages go and remove the plugins.
#[derive(Clone)]
pub struct Dir {
    /// The directory.
    pub path: PathBuf,
    /// Plugins the config turns on or off.
    pub toggles: Vec<(String, bool)>,
    /// Permissions that are requested and that the config does not approve.
    pub withheld: Vec<(String, String)>,
    pub(super) requested: Vec<(String, Vec<String>)>,
    /// Extra lines for the table of a plugin, such as `worlds`.
    pub extra: Vec<(String, String)>,
    /// The `[plugins] cache-dir`, if any.
    pub cache: Option<PathBuf>,
    files: Arc<Remove>,
}

/// Removes the directory when the last holder goes.
struct Remove(PathBuf);

impl Drop for Remove {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Dir {
    /// A directory that holds packages already, with the permissions that they request.
    pub fn from_parts(path: PathBuf, requested: Vec<(String, Vec<String>)>) -> Self {
        Self {
            files: Arc::new(Remove(path.clone())),
            path,
            toggles: Vec::new(),
            withheld: Vec::new(),
            requested,
            extra: Vec::new(),
            cache: None,
        }
    }

    /// Turns a plugin off or on in the config.
    pub fn toggle(mut self, id: &str, on: bool) -> Self {
        self.toggles.push((id.to_owned(), on));
        self
    }

    /// Adds lines to the config table of a plugin, such as a `worlds` list.
    pub fn set(mut self, id: &str, lines: &str) -> Self {
        self.extra.push((id.to_owned(), format!("{lines}\n")));
        self
    }

    /// Sets `[plugins] cache-dir`.
    pub fn cache(mut self, dir: &Path) -> Self {
        self.cache = Some(dir.to_path_buf());
        self
    }

    /// Leaves one permission of one plugin unapproved.
    pub fn withhold(mut self, id: &str, permission: &str) -> Self {
        self.withheld.push((id.to_owned(), permission.to_owned()));
        self
    }

    fn plugin_tables(&self) -> String {
        let mut out = String::new();
        for (id, requested) in &self.requested {
            let approved: Vec<String> = requested
                .iter()
                .filter(|p| !self.withheld.contains(&(id.clone(), (*p).clone())))
                .map(|p| format!("{p:?}"))
                .collect();
            let enabled = self
                .toggles
                .iter()
                .rev()
                .find(|(t, _)| t == id)
                .map_or(String::new(), |(_, on)| format!("enabled = {on}\n"));
            let extra: String = self
                .extra
                .iter()
                .filter(|(i, _)| i == id)
                .map(|(_, l)| l.clone())
                .collect();
            out += &format!(
                "[plugins.{id:?}]\n{enabled}{extra}permissions = {{ approved = [{}] }}\n",
                approved.join(", ")
            );
        }
        for (id, on) in &self.toggles {
            if !self.requested.iter().any(|(r, _)| r == id) {
                out += &format!("[plugins.{id:?}]\nenabled = {on}\n");
            }
        }
        out
    }
}

pub(super) fn built(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/wasm32-wasip2/release")
        .join(format!("{name}.wasm"));
    std::fs::read(&path)
        .unwrap_or_else(|_| panic!("{} is missing: run `cargo xtask plugins`", path.display()))
}

/// A directory that holds one package for each `(crate, manifests)` entry.
pub fn stage(packages: &[(&str, &[String])]) -> Dir {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orewyn-plugins-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut requested = Vec::new();
    for (i, (krate, manifests)) in packages.iter().enumerate() {
        for m in *manifests {
            let m = orewyn::plugin::Manifest::parse(m).expect("test manifest is valid");
            let perms = m.permissions.request.iter().cloned().collect();
            requested.push((m.id.to_string(), perms));
        }
        let text = manifests.join("\n---\n");
        let bytes = orewyn::plugin::wasm_with_manifests(&built(krate), &text);
        std::fs::write(dir.join(format!("{i}-{krate}.wasm")), bytes).unwrap();
    }
    Dir::from_parts(dir, requested)
}

#[allow(unused_imports, reason = "each test file uses some helpers")]
pub use super::manifests::{WORLD_PERMS, manifest, pings, world};
#[allow(unused_imports, reason = "each test file uses some helpers")]
pub use super::packages::{package_of, packages_of, status_package};

/// The hard deadline of a plugin call in a test, as in the plugin test harness: it is wall-clock
/// time, so a busy machine turns a long call into a trap at the 20 ms of an instance.
pub const HARD_DEADLINE: Duration = Duration::from_millis(250);

/// When [`HANG_TRAP`] traps a plugin that never returns: before the tick gives its call up.
pub const HANG_DEADLINE: Duration = Duration::from_millis(200);

/// Config lines for a test that hangs a plugin, to put after its top-level keys. No other test
/// traps that early: on a busy machine a call that returns takes longer than [`HANG_DEADLINE`].
pub const HANG_TRAP: &str = "[plugin-limits]\nhang-deadline-ms = 200\n";

/// The config for an instance with plugins from `dir`, with [`HARD_DEADLINE`] unless `extra` sets one.
pub fn config(dir: &Dir, extra: &str) -> Config {
    let parsed = Config::from_toml(&config_text(dir, extra)).expect("test config is valid");
    let mut config = super::clock::fast(parsed);
    if !extra.contains("hard-deadline-ms") {
        config.plugin_limits.hard_deadline = HARD_DEADLINE;
    }
    config
}

/// Lets every call of `config` run for 10 s, longer than a config file allows, for a test that
/// is not about deadlines. Both are wall-clock time.
pub fn patient(config: &mut Config) {
    config.plugin_limits = config.plugin_limits.raised(Some(10_000), None);
}

/// The TOML text of [`config`].
pub fn config_text(dir: &Dir, extra: &str) -> String {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let cache = dir.cache.as_ref().map_or_else(
        || "cache-dir = \"\"\n".to_owned(),
        |c| format!("cache-dir = {:?}\n", c.display().to_string()),
    );
    // The default world is vanilla; these tests want the void unless they name a world.
    let void = if extra.contains("[worlds.\"") {
        ""
    } else {
        "\n[worlds.\"orewyn:world\"]\n"
    };
    // A test with a stand-in for Mojang's services runs in online mode.
    let offline = if extra.contains("services-discovery-url") {
        ""
    } else {
        "online-mode = false\n"
    };
    format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n{offline}\
         {extra}\n[plugins]\napprove-all-permissions = false\ndir = {:?}\n{cache}{}{void}",
        dir.path.display().to_string(),
        dir.plugin_tables()
    )
}

/// Starts an instance with the plugins of `dir`.
pub async fn start(dir: &Dir, extra: &str) -> Instance {
    start_with(dir, extra, Vec::new()).await
}

/// Starts an instance with plugins and native plugins.
pub async fn start_with(dir: &Dir, extra: &str, natives: Vec<Box<dyn NativePlugin>>) -> Instance {
    try_start(dir, extra, natives)
        .await
        .expect("instance starts")
}

/// Like `start_with`, and returns the error of a refused start.
pub async fn try_start(
    dir: &Dir,
    extra: &str,
    natives: Vec<Box<dyn NativePlugin>>,
) -> anyhow::Result<Instance> {
    let text = config_text(dir, extra);
    let config = config(dir, extra);
    // A failed test leaves its recording in target/replays.
    let recording = if config.replay.record {
        orewyn::instance::replay::request(&config)?
    } else {
        Some(super::replays::capture(
            &config,
            &text,
            &dir.path,
            !natives.is_empty(),
        ))
    };
    // The task, and with it the directory, lasts as long as the test's runtime.
    let files = Arc::clone(&dir.files);
    tokio::spawn(async move {
        let _files = files;
        std::future::pending::<()>().await;
    });
    Instance::start_recorded(&config, natives, recording)
        .await
        .inspect(count_ticks)
}
