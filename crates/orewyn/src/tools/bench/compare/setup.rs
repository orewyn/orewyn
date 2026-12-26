//! The folder, settings and command line of each side.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::Command;

use super::{Options, SEED};
use crate::tools::bench::error::BenchError;

/// The files and command of one side.
pub struct Setup {
    /// The command that starts it, ready to spawn again for a restart.
    pub command: Command,
    /// The port it listens on.
    pub port: u16,
}

fn free_port() -> Result<u16, BenchError> {
    let l = std::net::TcpListener::bind("127.0.0.1:0")?;
    Ok(l.local_addr()?.port())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// The command that runs `program`, on the server's cores when they are set.
fn server_command(options: &Options, program: impl AsRef<std::ffi::OsStr>) -> Command {
    match &options.cores {
        Some((server, _)) => {
            let mut command = Command::new("taskset");
            command.args(["-c", server]).arg(program);
            command
        }
        None => Command::new(program),
    }
}

/// Moves every thread of this process to `cores`, away from the server.
///
/// # Errors
///
/// Fails if `taskset` does not work here; `--no-pin` runs without it.
pub fn pin_players(cores: &str) -> Result<(), BenchError> {
    let done = Command::new("taskset")
        .args(["-a", "-p", "-c", cores, &std::process::id().to_string()])
        .stdout(std::process::Stdio::null())
        .status()?;
    if done.success() {
        Ok(())
    } else {
        Err(BenchError::Limit(format!(
            "taskset could not pin to {cores}"
        )))
    }
}

/// A fresh vanilla server in `dir`.
///
/// # Errors
///
/// Fails if the template cannot be copied.
pub fn vanilla(options: &Options, dir: &Path) -> Result<Setup, BenchError> {
    copy_dir(&options.template, dir)?;
    let port = free_port()?;
    let mut properties = fs::OpenOptions::new()
        .append(true)
        .open(dir.join("server.properties"))?;
    let view = options.view_distance;
    writeln!(
        properties,
        "server-port={port}\nlevel-seed={SEED}\nview-distance={view}\n\
         simulation-distance={view}\nmax-players={}\n\
         level-type=minecraft\\\\:flat\ngenerate-structures=false",
        options.players + 10
    )?;
    let mut command = server_command(options, &options.java);
    command
        .current_dir(dir)
        .arg(format!("-Xmx{}", options.heap))
        .arg("-jar")
        .arg(&options.jar)
        .arg("nogui");
    Ok(Setup { command, port })
}

/// A fresh orewyn instance in `dir` with the spawn point in chunk `spawn`.
///
/// # Errors
///
/// Fails if the config cannot be written.
pub fn orewyn(
    root: &Path,
    binary: &Path,
    options: &Options,
    dir: &Path,
    spawn: (i32, i32),
) -> Result<Setup, BenchError> {
    fs::create_dir_all(dir)?;
    let port = free_port()?;
    let data = root.join("data/vanilla").display().to_string();
    let world = dir.join("world").display().to_string();
    let (x, z) = (spawn.0 * 16 + 8, spawn.1 * 16 + 8);
    let config = dir.join("orewyn.toml");
    fs::write(
        &config,
        format!(
            "bind = \"127.0.0.1\"\nport = {port}\nonline-mode = false\ndata-dir = {data:?}\n\
             max-connections-per-address = 100000\n\
             [worlds]\nview-distance = {}\n[worlds.\"orewyn:world\"]\nseed = \"{SEED}\"\n\
             spawn = [{x}.5, -60.0, {z}.5]\ngenerator = \"orewyn:flat\"\n\
             storage = \"vanilla:anvil\"\nlighting = \"vanilla:lighting\"\npath = {world:?}\n",
            options.view_distance
        ),
    )?;
    let mut command = server_command(options, binary);
    command
        .current_dir(dir)
        .arg("--config")
        .arg(&config)
        .arg("--metrics-out")
        .arg(dir.join("metrics.jsonl"))
        .env("RUST_LOG", "warn");
    Ok(Setup { command, port })
}
