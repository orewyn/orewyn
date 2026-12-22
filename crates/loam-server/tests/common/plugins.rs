//! Test plugins: the built components, staged in a directory with manifests.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::format_push_string,
    reason = "test setup fails loudly"
)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use loam_config::Config;
use loam_host::NativeFoundation;
use loam_server::Instance;

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A directory of packages that is removed when the test ends.
pub struct Dir {
    /// The directory.
    pub path: PathBuf,
    /// Plugins the config turns on or off.
    pub toggles: Vec<(String, bool)>,
    /// Permissions that are requested and that the config does not approve.
    pub withheld: Vec<(String, String)>,
    pub(super) requested: Vec<(String, Vec<String>)>,
    /// Extra lines for the table of a plugin: `scope`, `worlds`.
    pub extra: Vec<(String, String)>,
    /// The `[plugins] preset`, if any.
    pub preset: Option<String>,
    /// The `[plugins] cache-dir`, if any.
    pub cache: Option<PathBuf>,
}

impl Dir {
    /// A directory that holds packages already, with the permissions that they request.
    pub fn from_parts(path: PathBuf, requested: Vec<(String, Vec<String>)>) -> Self {
        Self {
            path,
            toggles: Vec::new(),
            withheld: Vec::new(),
            requested,
            extra: Vec::new(),
            preset: None,
            cache: None,
        }
    }

    /// Turns a plugin off or on in the config.
    pub fn toggle(mut self, id: &str, on: bool) -> Self {
        self.toggles.push((id.to_owned(), on));
        self
    }

    /// Adds lines to the config table of a plugin, such as `scope = "world"`.
    pub fn set(mut self, id: &str, lines: &str) -> Self {
        self.extra.push((id.to_owned(), format!("{lines}\n")));
        self
    }

    /// Sets `[plugins] cache-dir`.
    pub fn cache(mut self, dir: &Path) -> Self {
        self.cache = Some(dir.to_path_buf());
        self
    }

    /// Sets `[plugins] preset`.
    pub fn preset(mut self, preset: &str) -> Self {
        self.preset = Some(preset.to_owned());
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

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub(super) fn built(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/target/wasm32-wasip2/release")
        .join(format!("{name}.wasm"));
    std::fs::read(&path)
        .unwrap_or_else(|_| panic!("{} is missing: run `cargo xtask plugins`", path.display()))
}

/// A directory that holds one package for each `(crate, manifests)` entry.
pub fn stage(packages: &[(&str, &[String])]) -> Dir {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("loam-plugins-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut requested = Vec::new();
    for (i, (krate, manifests)) in packages.iter().enumerate() {
        for m in *manifests {
            let m = loam_plugin::Manifest::parse(m).expect("test manifest is valid");
            let perms = m.permissions.request.iter().cloned().collect();
            requested.push((m.id.to_string(), perms));
        }
        let text = manifests.join("\n---\n");
        let bytes = loam_plugin::wasm_with_manifests(&built(krate), &text);
        std::fs::write(dir.join(format!("{i}-{krate}.wasm")), bytes).unwrap();
    }
    Dir::from_parts(dir, requested)
}

#[allow(unused_imports, reason = "each test file uses some helpers")]
pub use super::manifests::{WORLD_PERMS, manifest, pings, region, world};

/// The config for an instance with plugins from `dir`.
pub fn config(dir: &Dir, extra: &str) -> Config {
    Config::from_toml(&config_text(dir, extra)).expect("test config is valid")
}

/// The TOML text of [`config`].
pub fn config_text(dir: &Dir, extra: &str) -> String {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let preset = dir
        .preset
        .as_ref()
        .map_or_else(String::new, |p| format!("preset = {p:?}\n"));
    let cache = dir.cache.as_ref().map_or_else(
        || "cache-dir = \"\"\n".to_owned(),
        |c| format!("cache-dir = {:?}\n", c.display().to_string()),
    );
    // The default world is vanilla; these tests want the void unless they name a world.
    let void = if extra.contains("[worlds.\"") {
        ""
    } else {
        "\n[worlds.\"loam:world\"]\n"
    };
    format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\nonline-mode = false\n\
         {extra}\n[plugins]\napprove-all-permissions = false\ndir = {:?}\n{preset}{cache}{}{void}",
        dir.path.display().to_string(),
        dir.plugin_tables()
    )
}

/// Starts an instance with the plugins of `dir`.
pub async fn start(dir: &Dir, extra: &str) -> Instance {
    start_with(dir, extra, Vec::new()).await
}

/// Starts an instance with plugins and native foundations.
pub async fn start_with(
    dir: &Dir,
    extra: &str,
    natives: Vec<Box<dyn NativeFoundation>>,
) -> Instance {
    try_start(dir, extra, natives)
        .await
        .expect("instance starts")
}

/// Like `start_with`, and returns the error of a refused start.
pub async fn try_start(
    dir: &Dir,
    extra: &str,
    natives: Vec<Box<dyn NativeFoundation>>,
) -> anyhow::Result<Instance> {
    let text = config_text(dir, extra);
    let config = Config::from_toml(&text).expect("test config is valid");
    // A failed test leaves its recording in target/replays.
    let recording = if config.replay.record {
        loam_server::replay::request(&config)?
    } else {
        Some(super::replays::capture(
            &config,
            &text,
            &dir.path,
            !natives.is_empty(),
        ))
    };
    Instance::start_recorded(&config, natives, recording).await
}

/// A directory with the example package that `cargo xtask plugins` builds.
pub fn example() -> Dir {
    example_of("loam_example_status")
}

/// A directory with one built example package, such as `loam_example_flat`.
pub fn example_of(name: &str) -> Dir {
    examples_of(&[name])
}

/// A directory with several built example packages.
pub fn examples_of(names: &[&str]) -> Dir {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("loam-example-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut requested = Vec::new();
    for name in names {
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../plugins/target/packages/{name}.wasm"));
        let bytes = std::fs::read(&from)
            .unwrap_or_else(|_| panic!("{} is missing: run `cargo xtask plugins`", from.display()));
        requested.extend(
            loam_plugin::manifests_from_wasm(&bytes)
                .expect("the example package has manifests")
                .iter()
                .map(|m| {
                    (
                        m.id.to_string(),
                        m.permissions.request.iter().cloned().collect(),
                    )
                }),
        );
        std::fs::write(dir.join(format!("{name}.wasm")), bytes).unwrap();
    }
    Dir::from_parts(dir, requested)
}
