//! Where a recorded upgrade keeps its region files. A world until 26.1 keeps the overworld
//! at its root and the other dimensions in `DIM-1` and `DIM1`, a later one keeps each under
//! `dimensions/`. Vanilla's upgrade (`forced`) always has the later layout.

#![allow(clippy::unwrap_used, reason = "test helpers")]

use std::path::{Path, PathBuf};

/// Each dimension and the folder of the old layout that holds it.
const DIMENSIONS: [(&str, &str); 3] = [
    ("overworld", ""),
    ("the_nether", "DIM-1"),
    ("the_end", "DIM1"),
];

/// Each file of `kind` (`region` or `entities`) of a recorded world's `input`, with the
/// file in `forced` that vanilla upgraded it to.
///
/// # Panics
///
/// If there is no overworld file: every recorded world has one, so the caller would
/// compare less than the world holds.
pub fn upgrade_files(world: &Path, kind: &str) -> Vec<(PathBuf, PathBuf)> {
    let input = world.join("input");
    let mut out = Vec::new();
    for (dimension, old) in DIMENSIONS {
        let current = format!("dimensions/minecraft/{dimension}/{kind}");
        let new = world.join("forced").join(&current);
        let Ok(files) = std::fs::read_dir(input.join(&current))
            .or_else(|_| std::fs::read_dir(input.join(old).join(kind)))
        else {
            continue;
        };
        for file in files.flatten() {
            // Vanilla leaves a region file empty when it wrote no chunk to it.
            if file.metadata().unwrap().len() > 0 {
                out.push((file.path(), new.join(file.file_name())));
            }
        }
    }
    let overworld = world.join("forced/dimensions/minecraft/overworld");
    assert!(
        out.iter().any(|(_, new)| new.starts_with(&overworld)),
        "{}: no overworld {kind} file to compare",
        world.display()
    );
    out.sort();
    out
}

#[test]
fn the_overworld_is_found_in_both_layouts() {
    for folder in ["region", "dimensions/minecraft/overworld/region"] {
        let world = tempfile::tempdir().unwrap();
        let dir = world.path().join("input").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("r.0.0.mca"), [0]).unwrap();
        let want = (
            dir.join("r.0.0.mca"),
            world
                .path()
                .join("forced/dimensions/minecraft/overworld/region/r.0.0.mca"),
        );
        assert_eq!(upgrade_files(world.path(), "region"), [want], "{folder}");
    }
}

#[test]
#[should_panic(expected = "no overworld region file")]
fn a_world_without_an_overworld_to_compare_fails() {
    let world = tempfile::tempdir().unwrap();
    upgrade_files(world.path(), "region");
}
