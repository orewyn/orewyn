//! `host:data-packs` and the value that a plugin gets for a function of a data pack
//! (ADR-0708).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use orewyn::instance::Instance;

use crate::common::building::{joined, providers};
use crate::common::folders::pack_meta;
use crate::common::lists::Lists;
use crate::common::plugins;
use crate::common::worlds::{message, seen};

fn put(world: &Path, file: &str, text: &str) {
    let path = world.join("datapacks").join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// `base` below `over`, which both have the dialog `t:hi`.
fn packs(world: &Path) {
    for name in ["base", "over"] {
        pack_meta(world, name);
        put(world, &format!("{name}/data/t/dialog/hi.json"), name);
    }
    for (name, lines) in [
        ("value", "return 7"),
        ("other", "return 5"),
        ("macro", "$return $(n)"),
        ("quiet", "say quiet"),
        ("deep", "function t:value\nreturn 2"),
        ("outer", "pack-run function t:value"),
    ] {
        put(
            world,
            &format!("base/data/t/function/{name}.mcfunction"),
            lines,
        );
    }
    let tag = r#"{"values": ["t:value", "t:other"]}"#;
    put(world, "base/data/t/tags/function/both.json", tag);
}

#[tokio::test]
async fn a_plugin_reads_the_data_packs_and_what_their_functions_return() {
    let dir = plugins::package_of("orewyn_test_data_packs");
    let world = dir.path.join("world");
    std::fs::create_dir_all(&world).unwrap();
    packs(&world);
    let lists = Lists::new("pack-plugin");
    lists.write("ops.json", "[]");
    let path = world.display().to_string();
    let worlds = format!(
        "gamemode = \"creative\"\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
         storage = \"vanilla:anvil\"\npath = {path:?}\nspawn = [0.5, 63.0, 0.5]\n"
    );
    let config = plugins::config(&dir, &(lists.toml() + &worlds));
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat)
        .await
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    instance.command("op Ann");
    seen(&mut ann, 600).await;

    for (line, told) in [
        ("pack-run function t:value", "ran 7"),
        ("pack-run function #t:both", "ran 12"),
        ("pack-run function t:macro {n: 41}", "ran 41"),
        // No function of the line returns a value.
        ("pack-run function t:quiet", "ran 1"),
        // What a function calls does not count for the line.
        ("pack-run function t:deep", "ran 2"),
        ("pack-run function t:none", "ran 0"),
        // A line that runs while a function does is answered when its own call ended.
        ("function t:outer", "ran 7"),
        ("pack-list data/t", "list dialog/ function/ tags/"),
        ("pack-read data/t/dialog/hi.json", "read over of base,over"),
        ("pack-read data/t/dialog/no.json", "read none of "),
    ] {
        ann.command(line).await.unwrap();
        let heard = seen(&mut ann, 600).await;
        assert!(heard.contains(&message(told)), "{line}: {heard:?}");
    }
    instance.shutdown().await;
}
