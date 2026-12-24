//! The current server generates new chunks around an upgraded world, which it blends with
//! the old ones. Without features and structures, so that terrain, surface, carvers and
//! biomes do not depend on the order in which chunks load.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use orewyn::storage::anvil::{REGION_CHUNKS, RegionFile};

use super::record::copy_world;
use super::{Release, session, world};
use crate::reference::pack;
use crate::reference::server::Server;

/// The new chunks: from `-RADIUS` to `RADIUS - 1` on both axes, less the old ones.
pub const RADIUS: i32 = 12;

/// What the data pack without features is made from.
pub struct Pack {
    /// The extracted vanilla `data/`.
    pub data: PathBuf,
    pub format: u64,
}

/// Writes `out/blend_input`, the full chunks of `expected`, and `out/blended`, which also
/// holds the chunks that the current server generated around them.
pub fn run(
    current: &Release,
    expected: &Path,
    dir: &Path,
    out: &Path,
    pack: &Pack,
    seed: i64,
) -> Result<()> {
    let folder = dir.join("world");
    copy_world(expected, &folder)?;
    // A chunk that the old server left half made keeps its old terrain in vanilla, and
    // orewyn generates it again: without them both blend with the same chunks.
    remove_unfinished(&world::overworld(&folder))?;
    copy_world(&folder, &out.join("blend_input"))?;
    pack::write(&folder, &pack.data, pack.format)?;
    let mut server = Server::start_with(
        &current.java,
        &current.jar,
        dir,
        seed,
        world::PROPERTIES,
        &[],
    )?;
    let result = load(&mut server, &folder);
    server.stop()?;
    result?;
    copy_world(&folder, &out.join("blended"))
}

fn load(server: &mut Server, folder: &Path) -> Result<()> {
    session::command(server, "tick freeze", "frozen")?;
    session::load_square(server, folder, RADIUS)?;
    session::unload(server)
}

/// Deletes the chunks of `region` that are not `full`.
fn remove_unfinished(region: &Path) -> Result<()> {
    let unfinished = world::chunks(region)?
        .into_iter()
        .filter(|(_, chunk)| !world::is_full(chunk));
    for ((x, z), _) in unfinished {
        let (rx, rz) = (x.div_euclid(REGION_CHUNKS), z.div_euclid(REGION_CHUNKS));
        let path = region.join(format!("r.{rx}.{rz}.mca"));
        let mut file =
            RegionFile::open(&path).with_context(|| format!("opening {}", path.display()))?;
        file.delete_chunk(x.rem_euclid(REGION_CHUNKS), z.rem_euclid(REGION_CHUNKS))?;
    }
    Ok(())
}
