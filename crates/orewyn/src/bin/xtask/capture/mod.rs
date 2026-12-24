//! `cargo xtask capture`: run the vanilla server, connect the test client to
//! it, and record everything the server sends into
//! `data/vanilla/<version>/captures/`. The capture tests then check that
//! every recorded packet decodes and encodes to the same bytes. Nothing it
//! writes is committed (ADR 0012).

use std::fs;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::reference::server::Server;
use crate::{flag_value, workspace_root};

/// The port the vanilla server listens on while capturing.
const PORT: u16 = 25_599;

/// A flat world starts fast. The server is offline, as every [`Server`] is, so the test client
/// needs no account.
const PROPERTIES: &str = "level-type=minecraft\\:flat\nwhite-list=false\n\
                          enforce-whitelist=false\nview-distance=4\nsimulation-distance=4\n\
                          motd=orewyn capture\n";

pub fn run(args: &[String]) -> Result<()> {
    if !args.iter().any(|a| a == "--accept-eula") {
        bail!(
            "the vanilla server needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
             pass --accept-eula to accept it"
        );
    }
    let root = workspace_root();
    let version = match flag_value(args, "--version") {
        Some(v) => v.to_owned(),
        None => crate::reference::target_version(&root)?,
    };
    let seconds = flag_value(args, "--seconds").unwrap_or("10");
    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    let jar = root.join(".cache").join(format!("server-{version}.jar"));
    if !jar.exists() {
        bail!(
            "{} not found: run `cargo xtask extract-data` first",
            jar.display()
        );
    }
    let out_dir = root.join("data/vanilla").join(&version).join("captures");
    fs::create_dir_all(&out_dir)?;
    let out = out_dir.join("vanilla-server.bin");

    let dir = root.join(".cache").join(format!("capture-{version}"));
    // A fresh world: nothing of an earlier run is left.
    if dir.exists() {
        fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    // A later line wins in `server.properties`, so this port replaces the reference one.
    let properties = format!("{PROPERTIES}server-port={PORT}\n");
    let mut server = Server::start(&java, &jar, &dir, 0, &properties)?;
    // With `--dimension-change` the server console moves the player to the End
    // half way through the recording, so the capture holds a vanilla dimension change.
    let change = args.iter().any(|a| a == "--dimension-change");
    let seconds = if change { "14" } else { seconds };
    let child = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "run",
            "--quiet",
            "-p",
            "orewyn",
            "--features",
            "testclient",
            "--example",
            "capture",
            "--",
        ])
        .arg(format!("127.0.0.1:{PORT}"))
        .arg(&out)
        .arg(seconds)
        .spawn()
        .context("could not run the capture client");
    let status = child.and_then(|mut c| {
        if change {
            std::thread::sleep(std::time::Duration::from_secs(8));
            server.command("execute in minecraft:the_end run tp Capture 0 100 0")?;
        }
        c.wait().context("the capture client did not finish")
    });
    server.stop()?;
    ensure!(status?.success(), "the capture client failed");
    if change {
        eprintln!("the capture holds a dimension change: see `dump_capture`");
    }
    eprintln!("wrote {}", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    /// Cargo only finds an example in a folder under `examples/` when the
    /// manifest declares it, so `--example` fails for one that is not.
    #[test]
    fn every_test_client_example_is_declared() -> anyhow::Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
        for entry in fs::read_dir(root.join("examples/testclient"))? {
            let name = entry?.file_name();
            let path = format!("path = \"examples/testclient/{}\"", name.display());
            anyhow::ensure!(manifest.contains(&path), "no [[example]] with {path}");
        }
        Ok(())
    }
}
