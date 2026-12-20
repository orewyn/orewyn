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
    requested: Vec<(String, Vec<String>)>,
    /// Extra lines for the table of a plugin: `scope`, `worlds`.
    pub extra: Vec<(String, String)>,
}

impl Dir {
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

fn built(name: &str) -> Vec<u8> {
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
    Dir {
        path: dir,
        toggles: Vec::new(),
        withheld: Vec::new(),
        requested,
        extra: Vec::new(),
    }
}

/// A manifest with the given extra TOML lines.
pub fn manifest(id: &str, extra: &str) -> String {
    format!("id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n{extra}\n")
}

/// A manifest that sets `fields` of the status ping. The test components
/// import the log, so every manifest asks for `host:log/write` and for
/// `perms`; `queries` is more TOML for the manifest.
pub fn pings(id: &str, fields: &[&str], perms: &[&str], queries: &str) -> String {
    let sets: Vec<String> = fields.iter().map(|f| format!("\"{f}\"")).collect();
    let mut all = vec!["host:log/write"];
    all.extend_from_slice(perms);
    let request: Vec<String> = all.iter().map(|p| format!("\"{p}\"")).collect();
    manifest(
        id,
        &format!(
            "[permissions]\nrequest = [{}]\n{queries}\n[events.\"loam:status/ping\"]\nsets = [{}]\n",
            request.join(", "),
            sets.join(", ")
        ),
    )
}

/// The config for an instance with plugins from `dir`.
pub fn config(dir: &Dir, extra: &str) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\nonline-mode = false\n\
         {extra}\n[plugins]\ndir = {:?}\n{}",
        dir.path.display().to_string(),
        dir.plugin_tables()
    );
    Config::from_toml(&text).expect("test config is valid")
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
    Instance::start_with(&config(dir, extra), natives).await
}

/// A directory with the example package that `cargo xtask plugins` builds.
pub fn example() -> Dir {
    example_of("loam_example_status")
}

/// A directory with one built example package, such as `loam_example_lobby`.
pub fn example_of(name: &str) -> Dir {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("loam-example-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../plugins/target/packages/{name}.wasm"));
    let bytes = std::fs::read(&from)
        .unwrap_or_else(|_| panic!("{} is missing: run `cargo xtask plugins`", from.display()));
    let requested = loam_plugin::manifests_from_wasm(&bytes)
        .expect("the example package has manifests")
        .iter()
        .map(|m| {
            (
                m.id.to_string(),
                m.permissions.request.iter().cloned().collect(),
            )
        })
        .collect();
    std::fs::write(dir.join("example.wasm"), bytes).unwrap();
    Dir {
        path: dir,
        toggles: Vec::new(),
        withheld: Vec::new(),
        requested,
        extra: Vec::new(),
    }
}

/// Every permission that the world test plugins may use.
pub const WORLD_PERMS: &[&str] = &[
    "host:log/write",
    "host:players/read",
    "host:worlds/read",
    "host:worlds/manage",
    "host:players/message",
    "host:bus/send",
];

/// A manifest for a plugin of the world tests: it asks for every permission
/// that the component might link, subscribes to the two world events, and
/// declares `safe` scopes. `kind` is `extension` or `foundation`.
pub fn world(id: &str, kind: &str, safe: &[&str], extra: &str) -> String {
    let perms: Vec<String> = WORLD_PERMS.iter().map(|p| format!("\"{p}\"")).collect();
    let safe: Vec<String> = safe.iter().map(|s| format!("\"{s}\"")).collect();
    format!(
        "id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"{kind}\"\n\
         [scaling]\nsafe = [{}]\n[permissions]\nrequest = [{}]\n\
         [events.\"loam:world/player-entered\"]\n[events.\"loam:world/player-left\"]\n{extra}\n",
        safe.join(", "),
        perms.join(", ")
    )
}
