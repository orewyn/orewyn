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
    let (min, max) = (-RADIUS * 16, RADIUS * 16 - 1);
    let area = format!("forceload add {min} {min} {max} {max}");
    command(server, &area, "force loaded")?;
    let started = Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(2));
        server.reply("save-all flush")?;
        // The server may still be writing: a failed read is tried again.
        let all = world::chunks(&world::overworld(folder)).map(|chunks| {
            (-RADIUS..RADIUS)
                .all(|z| (-RADIUS..RADIUS).all(|x| chunks.get(&(x, z)).is_some_and(world::is_full)))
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
