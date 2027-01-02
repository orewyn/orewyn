//! `cargo xtask reference-world`: a world that the vanilla server saved with containers,
//! items, a player, a time of day and pending scheduled ticks, into
//! `data/vanilla/<version>/reference-world/`. The round-trip tests open it with Orewyn and
//! compare what Orewyn saves with it. Nothing it writes is committed (ADR-0011).

mod commands;

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};

use crate::reference::server::Server;
use crate::upgrades::session;
use crate::{vanilla, workspace_root};

/// A port of its own, so other recordings can run at the same time.
const PORT: u16 = 25_597;
const PROPERTIES: &str = "level-type=minecraft\\:flat\nwhite-list=false\n\
                          enforce-whitelist=false\n";
/// How long the client stays, and the server waits for it.
const PLAY_SECONDS: &str = "60";
const JOIN_TIMEOUT: Duration = Duration::from_mins(5);

pub fn run(args: &[String]) -> Result<()> {
    vanilla::accept_eula(args, "vanilla server")?;
    let root = workspace_root();
    let version = vanilla::version(args, &root)?;
    let jar = vanilla::server_jar(&root, &version)?;
    let dir = root
        .join(".cache")
        .join(format!("reference-world-{version}"));
    let out = root
        .join("data/vanilla")
        .join(&version)
        .join("reference-world");
    vanilla::remove(&dir)?;
    vanilla::remove(&out)?;
    // Built before the server starts, so that the client joins at once.
    let client = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "build",
            "--quiet",
            "-p",
            "orewyn",
            "--features",
            "testclient",
        ])
        .args(["--example", "capture"])
        .status()?;
    ensure!(client.success(), "the client did not build");
    let properties = format!("{PROPERTIES}server-port={PORT}\n");
    let mut server = Server::start(&vanilla::java(args), &jar, &dir, 0, &properties)?;
    let result = record(&mut server, &root, &dir.join("capture.bin"));
    server.stop()?;
    result?;
    crate::files::copy_world(&dir.join("world"), &out)?;
    eprintln!("wrote {}", out.display());
    Ok(())
}

fn record(server: &mut Server, root: &std::path::Path, capture: &std::path::Path) -> Result<()> {
    session::command(server, "forceload add 0 0 15 15", "force loaded")?;
    let mut client = play(root, capture)?;
    let result = place(server);
    let status = client.wait().context("the client did not finish")?;
    result?;
    ensure!(status.success(), "the client failed");
    // The client has left, so the server has saved its data.
    session::command(server, "save-all flush", "Saved the game")
}

fn play(root: &std::path::Path, capture: &std::path::Path) -> Result<Child> {
    Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["run", "--quiet", "-p", "orewyn", "--features", "testclient"])
        .args(["--example", "capture", "--"])
        .arg(format!("127.0.0.1:{PORT}"))
        .arg(capture)
        .arg(PLAY_SECONDS)
        .spawn()
        .context("could not run the client")
}

fn place(server: &mut Server) -> Result<()> {
    let started = Instant::now();
    while !server
        .reply("data get entity Capture Pos")?
        .iter()
        .any(|l| l.contains("has the following entity data"))
    {
        if started.elapsed() > JOIN_TIMEOUT {
            bail!("the client did not join within {JOIN_TIMEOUT:?}");
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    for (line, success) in commands::all() {
        session::command(server, &line, success)?;
    }
    Ok(())
}
