//! The config of a run: the instance config of an admin, nothing more.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::tools::harness::package::Staged;
use crate::tools::harness::scenario::{Plan, PlayerStorage, world_ids};

/// The name of the `ops.json` of a run, beside the staged plugins.
pub const OPS_FILE: &str = "ops.json";

/// The TOML of an instance with the plugins of `dir`.
pub fn text(plan: &Plan, data: &Path, staged: &Staged) -> String {
    let Staged {
        dir,
        save,
        database,
        ids,
        ..
    } = staged;
    let data = data.display().to_string();
    let worlds = world_ids(&plan.worlds);
    let ops = dir.join(OPS_FILE).display().to_string();
    let mut out = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\nonline-mode = false\n\
         ops-file = {ops:?}\n\
         keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
         [worlds]\ndefault = {:?}\nview-distance = {}\n",
        worlds[0], plan.view_distance
    );
    for w in &worlds {
        let _ = writeln!(out, "[worlds.{w:?}]\nspawn = [0.5, 64.0, 0.5]");
        if let Some((_, dimension)) = plan.dimensions.iter().find(|(id, _)| id == w) {
            let _ = writeln!(out, "type = {dimension:?}");
        }
        if let Some(path) = saved_in(plan, save, &worlds, w) {
            let _ = writeln!(out, "storage = \"vanilla:anvil\"\npath = {path:?}");
        }
        let own = plan.generated.iter().find(|(id, ..)| id == w);
        let generator = own.map(|(_, g, _)| g).or(plan.generator.as_ref());
        let flat = plan.arena && own.is_none();
        if flat {
            out.push_str("generator = \"orewyn:flat\"\n");
        } else if let Some(g) = generator {
            let _ = writeln!(out, "generator = {g:?}");
        }
        if plan.physics {
            // Without light the sky is full everywhere, and nothing that spawns in the dark does.
            out.push_str("physics = \"vanilla:physics\"\nlighting = \"vanilla:lighting\"\n");
        }
        let native = plan.physics.then_some("vanilla:mobs");
        if let Some(mobs) = plan.mobs.as_deref().or(native) {
            let _ = writeln!(out, "mobs = {mobs:?}");
        }
        // The arena's world seed is the scenario's: without one, each run draws its own.
        let seed = own.map(|(.., seed)| seed.to_string());
        if let Some(seed) = seed.or_else(|| flat.then(|| plan.seed.to_string())) {
            let _ = writeln!(out, "seed = \"{seed}\"");
        }
        if flat {
            // A table of the world, so it comes after its keys. The floor's top is at y = 63.
            let _ = writeln!(
                out,
                "[worlds.{w:?}.flat]\nlayers = [\"minecraft:bedrock\", \"127*minecraft:stone\"]"
            );
        }
    }
    // The default is a file in the folder that the test runs in, which every run would share.
    let url = format!("sqlite:{}", database.join("orewyn.db").display());
    let _ = writeln!(out, "[database]\nurl = {url:?}");
    out.push_str("[plugin-reload]\npoll-ms = 100\ndebounce-ms = 50\n");
    let _ = write!(
        out,
        "[plugins]\ndir = {:?}\ncache-dir = \"\"\napprove-all-permissions = true\n",
        dir.display().to_string()
    );
    for part in &plan.without {
        let _ = writeln!(out, "{part:?} = false");
    }
    // A plugin that is off has its key above; a table of its own would state it twice.
    for id in ids.iter().filter(|id| !plan.without.contains(id)) {
        let _ = writeln!(
            out,
            "[plugins.{id:?}]
raise-limits = true"
        );
    }
    out
}

/// The folder under `save` that `world` is saved in, if it is. Players are saved with the default
/// world, the first. A restart keeps every world.
fn saved_in(plan: &Plan, save: &Path, worlds: &[String], world: &str) -> Option<String> {
    let index = worlds.iter().position(|id| id == world)?;
    let players = plan.player_storage == PlayerStorage::DefaultWorld;
    // Data packs are read from the folder of the default world.
    let packs = !plan.data_pack.is_empty();
    let kept = ((players || packs) && index == 0) || plan.restarts();
    kept.then(|| save.join(index.to_string()).display().to_string())
}

/// Writes the `config.toml` of each plugin that the scenario sets values for,
/// in its folder under `dir`.
///
/// # Errors
///
/// A folder or file that cannot be written, or an ID that is not valid.
pub fn write_settings(dir: &Path, values: &[(String, String, String)]) -> Result<(), String> {
    let mut tables: BTreeMap<&str, BTreeMap<&str, &str>> = BTreeMap::new();
    for (id, key, value) in values {
        tables.entry(id).or_default().insert(key, value);
    }
    for (id, table) in tables {
        let id: crate::plugin::PluginId = id.parse().map_err(|e| format!("{e}"))?;
        let folder = dir.join(id.folder());
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let mut text = String::new();
        for (key, value) in table {
            let _ = writeln!(text, "{key:?} = {value:?}");
        }
        std::fs::write(folder.join("config.toml"), text).map_err(|e| e.to_string())?;
    }
    Ok(())
}
