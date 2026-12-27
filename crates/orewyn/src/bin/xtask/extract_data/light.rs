//! The light properties of every block state, which the data generator does not report.
//!
//! `crates/orewyn/java/LightReport.java` runs against the server's own classes and writes
//! `reports/light.json`: emission, dampening, whether the shape counts and the face
//! occlusion masks. `orewyn::vanilla::light` reads it.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};
use orewyn::wire::NbtCompound;

use crate::workspace_root;

/// Scenes that the oracle writes, and the seed that makes them.
const ORACLE_SCENES: &str = "60";
const ORACLE_SEED: &str = "11";
/// Extra scenes of a dimension without sky light.
const ORACLE_DARK_SCENES: &str = "12";

/// Runs `LightReport` with the server's classes and libraries (unpacked by the data
/// generator into `cache`) and writes `<out>/reports/light.json`; then runs `LightOracle`, which
/// lights random worlds with the vanilla engine into `<out>/light-oracle/`.
pub fn run(java: &str, cache: &Path, id: &str, out: &Path) -> Result<()> {
    let classpath = classpath(cache, id)?;
    eprintln!("dumping block light properties");
    let report = out.join("reports/light.json");
    run_java(java, &classpath, "LightReport", &[report.as_os_str()])?;
    eprintln!("dumping block behaviour flags");
    run_java(
        java,
        &classpath,
        "BlockReport",
        &[
            out.join("reports/block_flags.json").as_os_str(),
            out.join("reports/block_classes.json").as_os_str(),
        ],
    )?;
    eprintln!("dumping new block entities");
    run_java(
        java,
        &classpath,
        "BlockEntityReport",
        &[out.join("reports/block_entities.nbt").as_os_str()],
    )?;
    block_entities_json(&out.join("reports"))?;
    eprintln!("dumping block hardness and the blocks that items place");
    let report = out.join("reports/behaviour.json");
    run_java(java, &classpath, "BehaviourReport", &[report.as_os_str()])?;
    eprintln!("dumping collision shapes");
    run_java(
        java,
        &classpath,
        "CollisionReport",
        &[out.join("reports/collision.json").as_os_str()],
    )?;
    eprintln!("dumping what pathfinding sees in the blocks");
    run_java(
        java,
        &classpath,
        "PathReport",
        &[out.join("reports/path.json").as_os_str()],
    )?;
    eprintln!("dumping what the spawn cycle needs");
    run_java(
        java,
        &classpath,
        "SpawnReport",
        &[out.join("reports/spawn.json").as_os_str()],
    )?;
    eprintln!("dumping what maps show of the blocks");
    run_java(
        java,
        &classpath,
        "MapColorReport",
        &[out.join("reports/map_colors.json").as_os_str()],
    )?;
    eprintln!("lighting random worlds with the vanilla engine");
    let scenes = out.join("light-oracle");
    run_java(
        java,
        &classpath,
        "LightOracle",
        &[
            scenes.as_os_str(),
            ORACLE_SCENES.as_ref(),
            ORACLE_SEED.as_ref(),
            ORACLE_DARK_SCENES.as_ref(),
        ],
    )
}

/// Rewrites `block_entities.nbt` as typed JSON, which the generator reads without an NBT
/// reader.
fn block_entities_json(reports: &Path) -> Result<()> {
    let nbt = reports.join("block_entities.nbt");
    let bytes = std::fs::read(&nbt).with_context(|| format!("reading {}", nbt.display()))?;
    let root = NbtCompound::decode_stored(&mut bytes.as_slice())?;
    let json = serde_json::to_string(&orewyn::storage::anvil::typed_entries(&root))?;
    std::fs::write(reports.join("block_entities.json"), json)?;
    std::fs::remove_file(nbt)?;
    Ok(())
}

/// The server's own classes and libraries, as the data generator unpacked them into `cache`.
pub fn classpath(cache: &Path, id: &str) -> Result<OsString> {
    let inner = cache.join(format!("versions/{id}/server-{id}.jar"));
    ensure!(
        inner.exists(),
        "{} is missing: `cargo xtask extract-data` unpacks it",
        inner.display()
    );
    let mut classpath = vec![inner];
    jars(&cache.join("libraries"), &mut classpath)?;
    Ok(std::env::join_paths(classpath)?)
}

pub(crate) fn run_java(java: &str, classpath: &OsStr, class: &str, args: &[&OsStr]) -> Result<()> {
    let out = Command::new(java)
        .arg("-cp")
        .arg(classpath)
        .arg(workspace_root().join(format!("crates/orewyn/java/{class}.java")))
        .args(args)
        .output()
        .with_context(|| format!("could not start {java}"))?;
    ensure!(
        out.status.success(),
        "{class} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(())
}

fn jars(dir: &Path, found: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::path);
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            jars(&path, found)?;
        } else if path.extension().is_some_and(|e| e == "jar") {
            found.push(path);
        }
    }
    Ok(())
}
