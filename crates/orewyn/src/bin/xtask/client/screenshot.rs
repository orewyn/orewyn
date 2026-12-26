//! `cargo xtask screenshot`: join a running offline instance with the real client as
//! `orewyn_camera` and save what it sees. It starts no instance and moves no player
//! (ADR i0312).

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};

use super::driver::Driver;
use super::launch::{self, JOIN_LIMIT, Session};
use crate::{flag_value, vanilla, workspace_root};

/// The name mortise's `camera` tool moves.
const PLAYER: &str = "orewyn_camera";
const ADDRESS: &str = "127.0.0.1:25565";
/// A software renderer takes about this much longer for every few chunks of distance.
const DISTANCE: u32 = 8;
/// How long the chunks must stay as they are before the picture counts as complete.
const SETTLED: Duration = Duration::from_secs(3);

pub fn run(args: &[String]) -> Result<()> {
    vanilla::accept_eula(args, "Minecraft client")?;
    let root = workspace_root();
    let java = vanilla::java(args);
    let version = vanilla::version(args, &root)?;
    let distance = flag_value(args, "--distance")
        .map_or(Ok(DISTANCE), str::parse)
        .context("--distance takes a number of chunks")?;
    let dir = root.join("target/screenshot");
    let out = flag_value(args, "--out").map_or_else(|| dir.join("screenshot.png"), PathBuf::from);
    std::fs::create_dir_all(&dir)?;
    let prepared = launch::prepare(&root, &java, &version, &dir)?;
    let session = Session {
        java: &java,
        version: &version,
        dir: &dir,
        player: PLAYER,
        address: flag_value(args, "--address").unwrap_or(ADDRESS),
        distance,
    };
    let mut game = launch::start(&prepared, &session)
        .context("could not join: is the instance running in offline mode?")?;
    let driver = &mut game.driver;
    driver.ask("hidehud")?;
    if args.iter().any(|a| a == "--follow") {
        follow(driver, std::io::stdin().lock(), std::io::stdout().lock())?;
    } else {
        let saved = take(driver, &out)?;
        writeln!(std::io::stdout(), "{}", saved.display())?;
    }
    let _ = driver.ask("quit");
    Ok(())
}

/// Takes one screenshot for each path read from `requests`, until they end. The one who asks
/// moves the camera between two paths.
fn follow(driver: &mut Driver, requests: impl BufRead, mut answers: impl Write) -> Result<()> {
    writeln!(answers, "joined")?;
    answers.flush()?;
    for request in requests.lines() {
        let request = request?;
        if request.trim().is_empty() {
            continue;
        }
        let saved = take(driver, Path::new(request.trim()))?;
        writeln!(answers, "saved {}", saved.display())?;
        answers.flush()?;
    }
    Ok(())
}

/// Waits for the chunks, then saves the screenshot, and says where it is.
fn take(driver: &mut Driver, out: &Path) -> Result<PathBuf> {
    // The client runs in its game folder, so it needs the whole path.
    let out = std::path::absolute(out)?;
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    settle(driver, SETTLED, JOIN_LIMIT)?;
    driver.screenshot(&out)?;
    Ok(out)
}

/// Waits until every visible section is built and no chunk came or went for `settled`.
fn settle(driver: &mut Driver, settled: Duration, limit: Duration) -> Result<()> {
    let start = Instant::now();
    let mut seen = String::new();
    let mut since = Instant::now();
    loop {
        let now = driver.ask("chunks")?;
        if now != seen {
            seen = now;
            since = Instant::now();
        } else if seen.ends_with(" true") && since.elapsed() >= settled {
            return Ok(());
        }
        ensure!(
            start.elapsed() < limit,
            "the chunks did not settle, last seen {seen:?}: try a smaller --distance"
        );
        std::thread::sleep(settled / 10);
    }
}

#[cfg(test)]
mod tests;
