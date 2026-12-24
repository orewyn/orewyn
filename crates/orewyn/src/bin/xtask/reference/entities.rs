//! `reference-chunks --entities`: entity and POI files written by the vanilla
//! server, into `data/vanilla/<version>/reference-entities/`.
//!
//! It then rewrites every file of that world with orewyn's codecs and starts the
//! vanilla server on the result: the server must report nothing and save the
//! same entity types and points of interest.

use std::fs;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::{Entity, EntityChunk};
use orewyn::storage::anvil::poi::{PoiChunk, PoiRecord};

use super::entity_commands::{CHUNKS, COMMANDS};
use super::server::Server;

const OVERWORLD: &str = "minecraft:overworld";
/// A port of its own, so a chunk recording can run at the same time.
const EXTRA: &str = "server-port=25599\nlevel-type=minecraft\\:flat\n";

/// The types the commands must have made. Vanilla does not save leash knots.
const EXPECTED: [&str; 11] = [
    "armor_stand",
    "block_display",
    "experience_orb",
    "falling_block",
    "glow_item_frame",
    "interaction",
    "item",
    "item_display",
    "item_frame",
    "painting",
    "text_display",
];

/// What a world holds: the sorted entity types, riders included, and the points.
type Contents = (Vec<String>, Vec<PoiRecord>);

pub fn run(java: &str, jar: &Path, scratch: &Path, out: &Path) -> Result<()> {
    if scratch.exists() {
        fs::remove_dir_all(scratch)?;
    }
    let world = scratch.join("world");
    session(java, jar, scratch, COMMANDS)?;
    let folder = WorldFolder::new(&world);
    let recorded = contents(&folder, false)?;
    for id in EXPECTED {
        ensure!(
            recorded.0.iter().any(|t| t == &format!("minecraft:{id}")),
            "the server saved no {id}: a summon command failed, see its log"
        );
    }
    for kind in ["entities", "poi"] {
        copy(&folder, out, kind)?;
    }
    contents(&folder, true)?;
    let problems = session(java, jar, scratch, &[])?;
    ensure!(
        problems.is_empty(),
        "vanilla reported problems with the files orewyn rewrote:\n{}",
        problems.join("\n")
    );
    let reopened = contents(&folder, false)?;
    ensure!(
        recorded == reopened,
        "vanilla saved other contents after orewyn rewrote the files:\n{recorded:?}\n{reopened:?}"
    );
    eprintln!(
        "wrote {}: {} entities, {} points of interest; vanilla reopened orewyn's rewrite",
        out.display(),
        recorded.0.len(),
        recorded.1.len()
    );
    Ok(())
}

/// One run of the server: the commands, then time for villagers to claim, then a save.
fn session(java: &str, jar: &Path, dir: &Path, commands: &[&str]) -> Result<Vec<String>> {
    let mut server = Server::start(java, jar, dir, 1, EXTRA)?;
    server.command("forceload add 0 0 31 31")?;
    std::thread::sleep(Duration::from_secs(5));
    for command in commands {
        server.command(command)?;
    }
    std::thread::sleep(Duration::from_secs(30));
    server.command("save-all flush")?;
    std::thread::sleep(Duration::from_secs(5));
    server.stop()?;
    let problems = server.problems();
    for line in &problems {
        eprintln!("server: {line}");
    }
    Ok(problems)
}

/// Reads every entity and POI chunk, and with `rewrite` writes each back through orewyn.
fn contents(folder: &WorldFolder, rewrite: bool) -> Result<Contents> {
    let (mut types, mut points) = (Vec::new(), Vec::new());
    let mut entities = folder.entities(OVERWORLD, false)?;
    let mut poi = folder.poi(OVERWORLD, false)?;
    for (x, z) in CHUNKS {
        let nbt = entities.read_nbt(x, z)?;
        if let Some(nbt) = nbt {
            let chunk = EntityChunk::decode(&nbt, "entities")?;
            chunk.entities.iter().for_each(|e| collect(e, &mut types));
            if rewrite {
                chunk.save(&mut entities, x, z, 0)?;
            }
        }
        if let Some(nbt) = poi.read_nbt(x, z)? {
            let chunk = PoiChunk::decode(&nbt, "poi")?;
            points.extend(chunk.sections.values().flat_map(|s| s.records().cloned()));
            if rewrite {
                chunk.save(&mut poi, x, z, 0)?;
            }
        }
    }
    types.sort();
    ensure!(
        !types.is_empty() && !points.is_empty(),
        "the server saved no entities or no points of interest"
    );
    Ok((types, points))
}

fn collect(entity: &Entity, out: &mut Vec<String>) {
    out.push(entity.id.clone().unwrap_or_default());
    entity.passengers.iter().for_each(|p| collect(p, out));
}

/// Copies the region files of `kind` into a world folder at `out`.
fn copy(folder: &WorldFolder, out: &Path, kind: &str) -> Result<()> {
    let from = folder.dimension_dir(OVERWORLD)?.join(kind);
    let to = WorldFolder::new(out).dimension_dir(OVERWORLD)?.join(kind);
    fs::create_dir_all(&to)?;
    for entry in fs::read_dir(&from).with_context(|| format!("{}", from.display()))? {
        let entry = entry?;
        fs::copy(entry.path(), to.join(entry.file_name()))?;
    }
    Ok(())
}
