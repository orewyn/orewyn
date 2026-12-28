//! Staging an instance: its config and plugin directory.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::tools::bench::error::BenchError;
use crate::tools::bench::scenario::{PluginSpec, Scenario};

/// The files of one instance.
pub struct Staged {
    /// The config file to pass with `--config`.
    pub config: PathBuf,
    /// The port the instance listens on.
    pub port: u16,
    /// The RCON port and password, when the scenario types commands.
    pub rcon: Option<(u16, String)>,
}

/// Writes the config and the plugin packages of `scenario` at `size` into `dir`.
///
/// # Errors
///
/// Fails if a file is missing: the instance config, or a plugin package
/// that `cargo xtask plugins` builds.
pub fn stage(
    root: &Path,
    scenario: &Scenario,
    size: u64,
    dir: &Path,
) -> Result<Staged, BenchError> {
    std::fs::create_dir_all(dir.join("plugins"))?;
    let port = free_port()?;
    let base_path = root.join(&scenario.instance.config);
    let base = std::fs::read_to_string(&base_path)
        .map_err(|e| BenchError::Instance(format!("{}: {e}", base_path.display())))?;
    let data = root.join("data/vanilla");
    let mut text = format!(
        "{base}\nbind = \"127.0.0.1\"\nport = {port}\ndata-dir = {:?}\n",
        data.display().to_string()
    );
    text += &worlds(scenario, size);
    if let Some(extra) = &scenario.instance.extra {
        text += &extra
            .replace("{dir}", &dir.display().to_string())
            .replace("{size}", &size.to_string());
        text.push('\n');
    }
    if !text.contains("[worlds.\"") {
        // The default world is vanilla; a scenario that names no world measures the void.
        text.push_str("[worlds.\"orewyn:world\"]\n");
    }
    if let Some(chunks) = scenario.instance.template_chunks {
        let at = dir.join("arena");
        super::template::write(&data, &at, chunks)?;
        let _ = write!(
            text,
            "[templates.\"test:arena\"]\nstorage = \"vanilla:anvil\"\npath = {:?}\npreload = true\n",
            at.display().to_string()
        );
    }
    let rcon = if scenario.console.is_empty() {
        None
    } else {
        let port = free_port()?;
        let password = rcon_password()?;
        let _ = write!(
            text,
            "[rcon]\nenabled = true\nport = {port}\npassword = {password:?}\n"
        );
        Some((port, password))
    };
    if scenario.instance.inspector {
        let path = dir.join("inspector.jsonl");
        let _ = write!(
            text,
            "[events.inspector]\nenabled = true\npath = {:?}\n",
            path.display().to_string()
        );
    }
    // No plugin cache: it would outlive the run, so that the first run (the baseline) would
    // compile the plugins and the later ones would not.
    let _ = writeln!(
        text,
        "[plugins]\ncache-dir = \"\"\ndir = {:?}",
        dir.join("plugins").display().to_string()
    );
    for (n, spec) in scenario.instance.plugins.iter().enumerate() {
        text += &plugin(root, spec, size, &dir.join("plugins"), n)?;
    }
    let config = dir.join("orewyn.toml");
    std::fs::write(&config, text)?;
    Ok(Staged { config, port, rcon })
}

/// A password of this run alone: loopback is open to every local user.
fn rcon_password() -> Result<String, BenchError> {
    let random =
        getrandom::u64().map_err(|e| BenchError::Instance(format!("no randomness: {e}")))?;
    Ok(format!("{random:016x}"))
}

/// A port that was free a moment ago.
pub(crate) fn free_port() -> Result<u16, BenchError> {
    let l = std::net::TcpListener::bind("127.0.0.1:0")?;
    Ok(l.local_addr()?.port())
}

/// The `[worlds]` tables: `w0` to `w{n-1}`, the first the default.
fn worlds(scenario: &Scenario, size: u64) -> String {
    let n = scenario
        .instance
        .worlds
        .as_ref()
        .map_or(0, |c| c.eval(size));
    if n == 0 {
        return String::new();
    }
    let mut out = format!("[worlds]\ndefault = \"bench:w0\"\nmax = {}\n", n + 1);
    for i in 0..n {
        let _ = writeln!(out, "[worlds.\"bench:w{i}\"]\nspawn = [0.5, 64.0, 0.5]");
    }
    out
}

/// The package and config tables of one plugin spec.
fn plugin(
    root: &Path,
    spec: &PluginSpec,
    size: u64,
    dir: &Path,
    n: usize,
) -> Result<String, BenchError> {
    let copies = spec.copies.eval(size);
    if copies == 0 {
        return Ok(String::new());
    }
    let snake = spec.package.replace('-', "_");
    let packaged = root.join(format!("test/plugins/target/packages/{snake}.wasm"));
    let (bytes, manifests) = if spec.manifest.trim().is_empty() {
        let bytes = read(&packaged)?;
        let found = crate::plugin::manifests_from_wasm(&bytes)
            .map_err(|e| BenchError::Instance(format!("{}: {e}", packaged.display())))?;
        let texts = found
            .iter()
            .map(|m| (m.id.to_string(), request(m)))
            .collect();
        (bytes, texts)
    } else {
        let wasm = read(&root.join(format!(
            "test/plugins/target/wasm32-wasip2/release/{snake}.wasm"
        )))?;
        let mut texts = Vec::new();
        let mut all = Vec::new();
        for i in 0..copies {
            let id = spec.id.replace("{i}", &i.to_string());
            let manifest = format!(
                "id = {id:?}\nversion = \"1.0.0\"\n{}\n",
                spec.manifest.replace("{i}", &i.to_string())
            );
            let parsed = crate::plugin::Manifest::parse(&manifest)
                .map_err(|e| BenchError::Instance(format!("manifest of {id}: {e}")))?;
            texts.push((id, request(&parsed)));
            all.push(manifest);
        }
        (
            crate::plugin::wasm_with_manifests(&wasm, &all.join("\n---\n")),
            texts,
        )
    };
    std::fs::write(dir.join(format!("{n}-{snake}.wasm")), bytes)?;
    let mut out = String::new();
    for (i, (id, perms)) in manifests.iter().enumerate() {
        write_settings(dir, id, &spec.settings, size, i)?;
        let _ = writeln!(
            out,
            "[plugins.{id:?}]\npermissions = {{ approved = [{perms}] }}"
        );
    }
    Ok(out)
}

/// Writes `settings` into the `config.toml` of the plugin's folder in `dir`.
fn write_settings(
    dir: &Path,
    id: &str,
    settings: &str,
    size: u64,
    i: usize,
) -> Result<(), BenchError> {
    if settings.is_empty() {
        return Ok(());
    }
    let id: crate::plugin::PluginId = id
        .parse()
        .map_err(|e| BenchError::Instance(format!("plugin ID {id}: {e}")))?;
    let folder = dir.join(id.folder());
    std::fs::create_dir_all(&folder)?;
    let text = settings
        .replace("{size}", &size.to_string())
        .replace("{i}", &i.to_string());
    Ok(std::fs::write(folder.join("config.toml"), text)?)
}

fn request(m: &crate::plugin::Manifest) -> String {
    let asked = &m.permissions;
    asked
        .request
        .iter()
        .chain(&asked.cluster_services)
        .map(|p| format!("{p:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn read(path: &Path) -> Result<Vec<u8>, BenchError> {
    std::fs::read(path).map_err(|e| {
        BenchError::Instance(format!(
            "{}: {e} (run `cargo xtask plugins` first)",
            path.display()
        ))
    })
}

#[cfg(test)]
mod tests;
