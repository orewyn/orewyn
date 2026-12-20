//! `cargo xtask capture`: run the vanilla server, connect the test client to
//! it, and record everything the server sends into
//! `data/vanilla/<version>/captures/`. The capture tests then check that
//! every recorded packet decodes and encodes to the same bytes. Nothing it
//! writes is committed (ADR 0012).

mod server;

use std::fs;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::{flag_value, workspace_root};

/// The port the vanilla server listens on while capturing.
const PORT: u16 = 25_599;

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
        None => target_version(&root)?,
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

    let mut server = server::Vanilla::start(&java, &jar, &root.join(".cache"), &version, PORT)?;
    let status = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "run",
            "--quiet",
            "-p",
            "loam-testclient",
            "--example",
            "capture",
            "--",
        ])
        .arg(format!("127.0.0.1:{PORT}"))
        .arg(&out)
        .arg(seconds)
        .status()
        .context("could not run the capture client");
    server.stop()?;
    ensure!(status?.success(), "the capture client failed");
    eprintln!("wrote {}", out.display());
    Ok(())
}

/// The release that `schema/java/version.toml` targets.
fn target_version(root: &std::path::Path) -> Result<String> {
    let text = fs::read_to_string(root.join("schema/java/version.toml"))?;
    let value: toml::Value = toml::from_str(&text)?;
    value
        .get("name")
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .context("version.toml has no name")
}
