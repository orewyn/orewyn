//! The current server upgrades a copy of an old world, in two steps.
//!
//! `--forceUpgrade` alone is not what a player's world looks like: it leaves
//! chunks from before 26 short of `full`, to have their biomes made again on
//! the next load. So its result is kept as `forced`, and then loaded and
//! saved once, which gives `expected`.

use std::path::Path;

use anyhow::Result;

use super::record::copy_world;
use super::{Release, session, world};
use crate::reference::server::Server;

/// Upgrades a copy of `input` into `out/forced` and `out/expected`.
pub fn run(current: &Release, input: &Path, dir: &Path, out: &Path, seed: i64) -> Result<()> {
    let folder = dir.join("world");
    copy_world(input, &folder)?;
    let start = |args: &[&str]| {
        Server::start_with(
            &current.java,
            &current.jar,
            dir,
            seed,
            world::PROPERTIES,
            args,
        )
    };
    start(&["--forceUpgrade"])?.stop()?;
    copy_world(&folder, &out.join("forced"))?;
    let mut server = start(&[])?;
    let result = load(&mut server, &folder);
    server.stop()?;
    result?;
    copy_world(&folder, &out.join("expected"))
}

fn load(server: &mut Server, folder: &Path) -> Result<()> {
    // Frozen ticks: furnaces, hives and the like stay as the upgrade left them.
    session::command(server, "tick freeze", "frozen")?;
    session::load(server, folder)?;
    session::unload(server)
}
