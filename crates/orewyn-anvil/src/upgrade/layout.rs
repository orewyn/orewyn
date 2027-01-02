//! Where versions before 26.1 kept their files, and where they are now.

use std::path::Path;

use super::Backup;
use super::backup::copy_tree;
use crate::error::AnvilError;
use orewyn_storage::file::{create_dir_synced, rename_synced};

/// Old path to new path, as the vanilla server moves them. Data that Orewyn does not read
/// moves unchanged.
const MOVES: [(&str, &str); 18] = [
    ("region", "dimensions/minecraft/overworld/region"),
    ("entities", "dimensions/minecraft/overworld/entities"),
    ("poi", "dimensions/minecraft/overworld/poi"),
    ("DIM-1/region", "dimensions/minecraft/the_nether/region"),
    ("DIM-1/entities", "dimensions/minecraft/the_nether/entities"),
    ("DIM-1/poi", "dimensions/minecraft/the_nether/poi"),
    ("DIM1/region", "dimensions/minecraft/the_end/region"),
    ("DIM1/entities", "dimensions/minecraft/the_end/entities"),
    ("DIM1/poi", "dimensions/minecraft/the_end/poi"),
    ("playerdata", "players/data"),
    ("stats", "players/stats"),
    ("advancements", "players/advancements"),
    (
        "data/raids.dat",
        "dimensions/minecraft/overworld/data/minecraft/raids.dat",
    ),
    (
        "DIM-1/data/raids.dat",
        "dimensions/minecraft/the_nether/data/minecraft/raids.dat",
    ),
    (
        "DIM1/data/raids_end.dat",
        "dimensions/minecraft/the_end/data/minecraft/raids.dat",
    ),
    ("data/scoreboard.dat", "data/minecraft/scoreboard.dat"),
    (
        "data/random_sequences.dat",
        "data/minecraft/random_sequences.dat",
    ),
    ("data/idcounts.dat", "data/minecraft/maps/last_id.dat"),
];

/// Moves each old file or folder to its new place. The original goes to the backup first,
/// and the new place is a copy of it, so a stopped move can run again.
pub(super) fn migrate(world: &Path, backup: &Backup) -> Result<(), AnvilError> {
    let maps = map_moves(world)?;
    let moves = MOVES
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .chain(maps);
    for (old, new) in moves {
        let from = world.join(&old);
        let kept = backup.path(Path::new(&old));
        if from.exists() && !kept.exists() {
            if let Some(dir) = kept.parent() {
                create_dir_synced(dir).map_err(|e| AnvilError::io(dir, e))?;
            }
            rename_synced(&from, &kept).map_err(|e| AnvilError::io(&from, e))?;
        }
        let to = world.join(&new);
        if kept.exists() && !to.exists() {
            copy_tree(&kept, &to)?;
        }
    }
    Ok(())
}

/// `data/map_<n>.dat` to `data/minecraft/maps/<n>.dat`.
fn map_moves(world: &Path) -> Result<Vec<(String, String)>, AnvilError> {
    let data = world.join("data");
    if !data.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&data).map_err(|e| AnvilError::io(&data, e))? {
        let entry = entry.map_err(|e| AnvilError::io(&data, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(n) = name
            .strip_prefix("map_")
            .and_then(|n| n.strip_suffix(".dat"))
        {
            out.push((
                format!("data/{name}"),
                format!("data/minecraft/maps/{n}.dat"),
            ));
        }
    }
    out.sort();
    Ok(out)
}
