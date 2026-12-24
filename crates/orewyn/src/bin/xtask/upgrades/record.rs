//! One old version: run its server, then upgrade a copy of its world.

use std::fs;
use std::path::Path;

use anyhow::Result;
use serde_json::json;

use super::fixture::{self, Era};
use super::session::{self, RADIUS};
use super::{Release, blend, upgrade, world};
use crate::files::copy_dir;
use crate::reference::server::Server;

/// The fixed seed of every upgrade reference.
const SEED: i64 = 12_345;

/// Records `input`, `forced`, `expected` and `blended` of `old` into `out`, working in
/// `scratch`.
pub fn one(
    old: &Release,
    current: &Release,
    scratch: &Path,
    out: &Path,
    pack: &blend::Pack,
) -> Result<()> {
    for dir in [scratch, out] {
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
    }
    let run = scratch.join("old");
    eprintln!("{}: generating with {}", old.version, old.java);
    let problems = generate(old, &run)?;
    let input = out.join("input");
    copy_world(&run.join("world"), &input)?;
    eprintln!("{}: upgrading with {}", old.version, current.version);
    upgrade::run(current, &input, &scratch.join("new"), out, SEED)?;
    let expected = out.join("expected");
    eprintln!("{}: generating around the upgraded world", old.version);
    blend::run(current, &expected, &scratch.join("blend"), out, pack, SEED)?;
    let before = world::chunks(&world::overworld(&input))?;
    let after = world::chunks(&world::overworld(&expected))?;
    let manifest = json!({
        "version": old.version,
        "upgraded_by": current.version,
        "seed": SEED,
        "generate_structures": false,
        "chunk_min": [-RADIUS, -RADIUS],
        "chunk_max": [RADIUS - 1, RADIUS - 1],
        "input_data_versions": world::data_versions(&before),
        "expected_data_versions": world::data_versions(&after),
        "input_chunks": before.len(),
        "blend_chunk_min": [-blend::RADIUS, -blend::RADIUS],
        "blend_chunk_max": [blend::RADIUS - 1, blend::RADIUS - 1],
        "expected_chunks": after.len(),
        "old_server_problems": problems,
    });
    fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    eprintln!("wrote {}", out.display());
    Ok(())
}

/// Copies a world folder, without the lock of the server that wrote it.
pub fn copy_world(from: &Path, to: &Path) -> Result<()> {
    copy_dir(from, to)?;
    let _ = fs::remove_file(to.join("session.lock"));
    Ok(())
}

/// Generates the chunks and places the fixture. Returns what the server
/// complained about.
fn generate(old: &Release, dir: &Path) -> Result<Vec<String>> {
    let era = Era::of(&old.version)?;
    let mut server = Server::start_with(&old.java, &old.jar, dir, SEED, world::PROPERTIES, &[])?;
    let result = place(&mut server, era, dir);
    let problems = server.problems();
    server.stop()?;
    result.map(|()| problems)
}

fn place(server: &mut Server, era: Era, dir: &Path) -> Result<()> {
    // No random ticks: the fixture stays as the commands left it.
    session::command(server, &fixture::no_random_ticks(era), "set to")?;
    session::load(server, &dir.join("world"))?;
    for (line, success) in fixture::commands(era) {
        session::command(server, &line, success)?;
    }
    session::unload(server)
}
