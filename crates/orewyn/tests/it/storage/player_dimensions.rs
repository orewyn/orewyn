//! A player file names the dimensions of its save as vanilla does, and the player is back where
//! the file says ([ADR-3761](../../../../../docs/adr/ADR-3761-a-player-file-names-the-dimensions-of-its-save.md)).

use std::path::{Path, PathBuf};

use orewyn::protocol::{Nbt, NbtCompound, NbtList};
use orewyn::storage::anvil::read_gzip_nbt;

use crate::common::building::joined;
use crate::common::portals::{arrives, save, start};
use crate::common::worlds::join;
use crate::containers::enchanting::write_gzip_nbt;

const AT: [f64; 3] = [5.5, 63.0, -3.5];

fn player_file(folder: &Path) -> PathBuf {
    let files = std::fs::read_dir(folder.join("players/data")).unwrap();
    let mut files = files.map(|file| file.unwrap().path());
    files
        .find(|file| file.extension().is_some_and(|x| x == "dat"))
        .expect("the player is saved")
}

fn place(pos: [i32; 3]) -> NbtCompound {
    NbtCompound::new()
        .with("dimension", Nbt::String("minecraft:the_nether".to_owned()))
        .with("pos", Nbt::IntArray(pos.to_vec()))
}

/// The dimension of the compound `key` of a player file.
fn dimension_of<'a>(root: &'a NbtCompound, key: &str) -> Option<&'a str> {
    root.get(key)?.as_compound()?.get("dimension")?.as_str()
}

#[tokio::test]
async fn a_player_that_vanilla_saved_is_back_in_its_dimension() {
    let dir = tempfile::tempdir().unwrap();
    let config = save(dir.path(), "creative");
    let instance = start(&config).await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;

    let file = player_file(dir.path());
    let mut root = read_gzip_nbt(&file).unwrap();
    let dimension = root.get("Dimension").and_then(Nbt::as_str);
    assert_eq!(dimension, Some("minecraft:overworld"));

    // As vanilla saves a player in the Nether.
    root.insert("Dimension", Nbt::String("minecraft:the_nether".to_owned()));
    let position = Nbt::List(NbtList::new(AT.map(Nbt::Double).to_vec()).unwrap());
    root.insert("Pos", position.clone());
    root.insert("respawn", Nbt::Compound(place([1, 64, 2])));
    root.insert("LastDeathLocation", Nbt::Compound(place([3, 64, 4])));
    write_gzip_nbt(&file, &root);

    let instance = start(&config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let arrival = arrives(&mut ann).await;
    assert_eq!(arrival.dimension, "orewyn:nether");
    assert_eq!(arrival.position, AT.into());
    drop(ann);
    instance.shutdown().await;

    let root = read_gzip_nbt(&file).unwrap();
    let dimension = root.get("Dimension").and_then(Nbt::as_str);
    assert_eq!(dimension, Some("minecraft:the_nether"));
    assert_eq!(root.get("Pos"), Some(&position));
    for key in ["respawn", "LastDeathLocation"] {
        assert_eq!(
            dimension_of(&root, key),
            Some("minecraft:the_nether"),
            "{key}"
        );
    }
}
