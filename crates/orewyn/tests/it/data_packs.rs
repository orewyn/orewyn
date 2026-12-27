//! Which data packs of a world are read, and in which order, as an operator sees it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::io::Write as _;
use std::path::Path;

use crate::common;

use common::building::{joined, start, world};
use common::folders::pack_meta;
use common::lists::Lists;
use common::logs;
use common::rcon::Rcon;
use common::worlds::{message, seen};
use orewyn::tools::testclient::Seen;
use orewyn::wire::{Nbt, NbtCompound, NbtList};

fn put(folder: &Path, file: &str, text: &str) {
    let path = folder.join("datapacks").join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The files of the pack `name`: its own function in the tag `t:all`, and `t:who`.
fn files(folder: &Path, name: &str) {
    let tag = format!(r#"{{"values": ["t:{name}"]}}"#);
    put(
        folder,
        &format!("{name}/data/t/tags/function/all.json"),
        &tag,
    );
    let say = format!("say {name}");
    for function in [name, "who"] {
        let file = format!("{name}/data/t/function/{function}.mcfunction");
        put(folder, &file, &say);
    }
}

/// A `level.dat` whose `DataPacks` lists are these.
fn level(folder: &Path, enabled: &[&str], disabled: &[&str]) {
    let list = |names: &[&str]| {
        let names = names.iter().map(|n| Nbt::String((*n).into())).collect();
        Nbt::List(NbtList::new(names).unwrap())
    };
    let packs = NbtCompound::new()
        .with("Enabled", list(enabled))
        .with("Disabled", list(disabled));
    let data = NbtCompound::new().with("DataPacks", Nbt::Compound(packs));
    let root = NbtCompound::new().with("Data", Nbt::Compound(data));
    let mut bytes = Vec::new();
    root.encode_named("", &mut bytes);
    let file = std::fs::File::create(folder.join("level.dat")).unwrap();
    let mut gzip = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    gzip.write_all(&bytes).unwrap();
    gzip.finish().unwrap();
}

#[tokio::test]
async fn the_packs_are_those_of_level_dat_in_its_order() {
    logs::capture();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path();
    // `b` before `a` by the list, `c` is in neither list, `off` is disabled.
    for name in ["a", "b", "c", "off"] {
        pack_meta(path, name);
        files(path, name);
    }
    // No `pack.mcmeta`: no pack.
    files(path, "bare");
    put(path, "c/data/t/advancement/r.json", "{}");
    level(path, &["vanilla", "file/b", "file/a"], &["file/off"]);
    let lists = Lists::new("data-packs");
    lists.write("ops.json", "[]");
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let extra = lists.toml() + &world("creative", 0.5, Some(path)) + rcon;
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 600).await;
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());

    console.run("function #t:all").await;
    console.run("function t:who").await;
    for name in ["off", "bare"] {
        console.run(&format!("function t:{name}")).await;
    }
    let mut heard = seen(&mut ann, 600).await;
    heard.retain(|s| matches!(s, Seen::Message(_)));
    // The tag adds up in the order of the packs, and the last pack wins `t:who`.
    let said = ["b", "a", "c", "c"].map(|n| message(&format!("[Rcon] {n}")));
    assert_eq!(heard, said);
    assert!(logs::has_line(&[
        "a data pack is left out",
        "bare",
        "no pack.mcmeta"
    ]));
    assert!(logs::has_line(&[
        "holds kinds that are not read",
        "datapacks/c",
        "advancement"
    ]));
    instance.shutdown().await;
}
