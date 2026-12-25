//! The config of a run: the instance config of an admin, nothing more.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::tools::harness::package::Staged;
use crate::tools::harness::scenario::{Plan, PlayerStorage, world_ids};

/// The name of the `ops.json` of a run, beside the staged plugins.
pub const OPS_FILE: &str = "ops.json";

/// A scope that a run puts the plugins at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeKind {
    /// One copy for the instance.
    Instance,
    /// One copy for each world.
    World,
    /// One copy for each region.
    Region,
}

impl ScopeKind {
    /// `instance`, `world` or `region`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Instance => "instance",
            Self::World => "world",
            Self::Region => "region",
        }
    }
}

/// The TOML of an instance with the plugins of `dir` at `scope`. Only the
/// 0.0.6 keys `regions.merge-buffer-sections` and `regions.split-delay-ticks`
/// differ from an admin's defaults
/// ([ADR 0091](../../../docs/adr/0091-how-the-harness-forces-regions-merges-and-splits.md)).
pub fn text(plan: &Plan, data: &Path, staged: &Staged, scope: ScopeKind) -> String {
    let Staged {
        dir,
        save,
        ids,
        test_ids,
        ..
    } = staged;
    let data = data.display().to_string();
    let worlds = world_ids(&plan.worlds);
    let ops = dir.join(OPS_FILE).display().to_string();
    let mut out = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\nonline-mode = false\n\
         ops-file = {ops:?}\n\
         keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
         [worlds]\ndefault = {:?}\nview-distance = 2\n",
        worlds[0]
    );
    for w in &worlds {
        let _ = writeln!(out, "[worlds.{w:?}]\nspawn = [0.5, 64.0, 0.5]");
        // Players are saved with the default world, the first.
        if plan.player_storage == PlayerStorage::DefaultWorld && *w == worlds[0] {
            let path = save.display().to_string();
            let _ = writeln!(out, "storage = \"vanilla:anvil\"\npath = {path:?}");
        }
        let own = plan.generated.iter().find(|(id, ..)| id == w);
        let generator = own.map(|(_, g, _)| g).or(plan.generator.as_ref());
        let flat = plan.arena && own.is_none();
        if flat {
            out.push_str("generator = \"vanilla:overworld\"\npreset = \"flat\"\n");
        } else if let Some(g) = generator {
            let _ = writeln!(out, "generator = {g:?}");
        }
        if plan.physics {
            out.push_str("physics = \"vanilla:physics\"\n");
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
                "[worlds.{w:?}.flat]\nlayers = [\"minecraft:bedrock\", \"127*minecraft:stone\"]\n\
                 structure-sets = []"
            );
        }
    }
    out.push_str("[regions]\nmerge-buffer-sections = 1\nsplit-delay-ticks = 4\n");
    out.push_str("[plugin-reload]\npoll-ms = 100\ndebounce-ms = 50\nbudget-ms = 49\n");
    let _ = write!(
        out,
        "[plugins]\ndir = {:?}\ncache-dir = \"\"\n",
        dir.display().to_string()
    );
    for id in ids {
        let list: Vec<String> = worlds.iter().map(|w| format!("{w:?}")).collect();
        // Only the plugins under test change scope; the others stay at instance scope.
        let at = if test_ids.contains(id) {
            scope
        } else {
            ScopeKind::Instance
        };
        match at {
            ScopeKind::Instance => {
                let _ = writeln!(
                    out,
                    "[plugins.{id:?}]\nraise-limits = true\nworlds = [{}]",
                    list.join(", ")
                );
            }
            _ => {
                let _ = writeln!(
                    out,
                    "[plugins.{id:?}]\nraise-limits = true\nscope = {:?}\nworlds = [{}]",
                    at.name(),
                    list.join(", ")
                );
            }
        }
    }
    out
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
