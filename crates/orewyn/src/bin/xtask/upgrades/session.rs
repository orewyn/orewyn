//! What both servers are asked to do on their console.

use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use super::world;
use crate::reference::server::Server;

/// The chunks of the reference: from `-RADIUS` to `RADIUS - 1` on both axes.
pub const RADIUS: i32 = 4;
/// How long the chunks may take to reach `full`.
const LOAD_TIMEOUT: Duration = Duration::from_mins(10);

/// Runs a command and fails unless the server's answer contains `success`, or
/// if the server could not read a part of the block entity data.
pub fn command(server: &mut Server, line: &str, success: &str) -> Result<()> {
    let reply = server.reply(line)?;
    let dropped = reply.iter().any(|l| l.contains("Serialization errors"));
    if dropped || !reply.iter().any(|l| l.contains(success)) {
        bail!("{line:?} failed: {}", reply.join("\n"));
    }
    Ok(())
}

/// Force-loads the reference chunks of the world in `folder` and waits until
/// all of them are saved with status `full`.
pub fn load(server: &mut Server, folder: &Path) -> Result<()> {
    load_square(server, folder, RADIUS)
}

/// [`load`] for the chunks from `-radius` to `radius - 1`.
pub fn load_square(server: &mut Server, folder: &Path, radius: i32) -> Result<()> {
    // One `forceload` command takes at most 256 chunks.
    let starts = (-radius..radius).step_by(16);
    for z in starts.clone() {
        for x in starts.clone() {
            let (max_x, max_z) = ((x + 16).min(radius), (z + 16).min(radius));
            let area = format!(
                "forceload add {} {} {} {}",
                x * 16,
                z * 16,
                max_x * 16 - 1,
                max_z * 16 - 1
            );
            command(server, &area, "force loaded")?;
        }
    }
    let started = Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(2));
        server.reply("save-all flush")?;
        // The server may still be writing: a failed read is tried again.
        let all = world::chunks(&world::overworld(folder)).map(|chunks| {
            (-radius..radius)
                .all(|z| (-radius..radius).all(|x| chunks.get(&(x, z)).is_some_and(world::is_full)))
        });
        if matches!(all, Ok(true)) {
            return Ok(());
        }
        if started.elapsed() > LOAD_TIMEOUT {
            all?;
            bail!("the chunks did not reach status full in {LOAD_TIMEOUT:?}");
        }
    }
}

/// Releases the chunks, so the next server does not tick them, and saves.
pub fn unload(server: &mut Server) -> Result<()> {
    command(server, "forceload remove all", "nmarked all force loaded")?;
    server.reply("save-all flush")?;
    Ok(())
}
