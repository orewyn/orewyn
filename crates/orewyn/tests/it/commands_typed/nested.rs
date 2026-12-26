//! A plugin's command that `execute` and functions run: it gets the executor, the
//! place and the world, runs in order and gives its result to `return run`.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::common;

use common::clients::only;
use common::lists::{Lists, run};
use common::plugins;
use common::rcon::Rcon;
use common::worlds::{join, message, seen};

const FUNCTIONS: [(&str, &str); 7] = [
    ("score", "return run score 7\nsay not"),
    ("fail", "return run fail\nsay not"),
    // The block that the plugin puts is there for the next line.
    (
        "mark",
        "mark 3 70 3\nreturn run execute if block 3 70 3 stone",
    ),
    ("as", "execute as @a run whoami"),
    ("ran", "return run rerun score 9"),
    (
        "ordered",
        "rerun mark 5 70 5\nreturn run execute if block 5 70 5 stone",
    ),
    ("failed", "return run rerun fail"),
];

fn pack(folder: &Path) {
    let root = folder.join("datapacks/tests/data/t/function");
    std::fs::create_dir_all(&root).unwrap();
    for (name, text) in FUNCTIONS {
        std::fs::write(root.join(format!("{name}.mcfunction")), text).unwrap();
    }
}

fn worlds(folder: &Path) -> String {
    format!(
        "[worlds]\ndefault = \"orewyn:lobby\"\n[worlds.\"orewyn:lobby\"]\n\
         spawn = [0.5, 64.0, 0.5]\nstorage = \"vanilla:anvil\"\npath = {:?}\n\
         [worlds.\"orewyn:arena\"]\nspawn = [0.5, 100.0, 0.5]\n",
        folder.display()
    )
}

async fn served(folder: &Path, name: &str) -> (plugins::Dir, Instance, TestClient, Rcon) {
    pack(folder);
    let lists = Lists::new(name);
    let toml = format!(
        "{}{}\n[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n",
        lists.toml(),
        worlds(folder)
    );
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 600).await;
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    (dir, instance, ann, console)
}

#[tokio::test]
async fn execute_and_functions_run_a_plugin_command_at_their_place() {
    let folder = tempfile::tempdir().unwrap();
    let (_dir, instance, mut ann, mut console) = served(folder.path(), "nested").await;
    assert_eq!(
        console.run("execute run whoami").await,
        "nothing at 0.0 0.0 0.0 in orewyn:lobby",
    );
    assert_eq!(
        console
            .run("execute as Ann positioned 3 70 3 run whoami")
            .await,
        "minecraft:player at 3.5 70.0 3.5 in orewyn:lobby",
    );
    assert_eq!(
        run(&mut ann, "execute positioned 1 2 3 run whoami").await,
        [message("minecraft:player at 1.5 2.0 3.5 in orewyn:lobby")],
    );
    assert_eq!(
        console.run("execute run hello").await,
        "The command hello needs a player",
    );
    for (function, result) in [("score", 7), ("fail", 0), ("mark", 1)] {
        assert_eq!(
            console.run(&format!("function t:{function}")).await,
            format!("Running function t:{function}\nFunction t:{function} returned {result}"),
        );
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn the_kinds_of_vanilla_commands_reach_a_plugin_typed() {
    let folder = tempfile::tempdir().unwrap();
    let (_dir, instance, _ann, mut console) = served(folder.path(), "kinds").await;
    assert_eq!(
        console
            .run("execute positioned 10 64 20 rotated 90 10 run kinds ~1 ~ ~ 3 ~ 5 7 ~ ~5 ~-90 ..4")
            .await,
        "[11, 64, 20] [3, 20] [5.5, 7.5] [90.0, 15.0] 0 None Some(4.0)"
    );
    assert_eq!(
        console
            .run("names speed diamond \"a b\" {Count:2} hello @a[limit=1] there")
            .await,
        "minecraft:speed minecraft:diamond [a b] {Count:2} hello Ann there"
    );
    assert_eq!(
        console.run("names speed Bad \"x\" {} hi").await,
        "Not an ID: Bad"
    );
    instance.shutdown().await;
}

/// A command of a plugin takes the place of the built-in command of its name, its
/// aliases with it, for players, the console and functions.
#[tokio::test]
async fn a_plugin_takes_the_name_of_a_vanilla_command() {
    let folder = tempfile::tempdir().unwrap();
    let (_dir, instance, mut ann, mut console) = served(folder.path(), "taken").await;
    for line in ["msg Ann hi", "tell Ann hi", "w Ann hi"] {
        assert_eq!(run(&mut ann, line).await, [message("1 heard hi")], "{line}");
        assert_eq!(console.run(line).await, "1 heard hi", "{line}");
    }
    assert_eq!(console.run("execute run msg Ann hi").await, "1 heard hi");
    instance.shutdown().await;
}

/// A plugin runs another command as `execute` does, reads its result and cannot pass the
/// level of who it runs for.
#[tokio::test]
async fn a_plugin_runs_another_command_and_reads_its_result() {
    let folder = tempfile::tempdir().unwrap();
    let (_dir, instance, mut ann, mut console) = served(folder.path(), "run").await;
    assert_eq!(
        console.run("rerun whoami").await,
        "nothing at 0.0 0.0 0.0 in orewyn:lobby"
    );
    assert_eq!(console.run("ran").await, "Some((5, 1, true))");
    assert_eq!(console.run("rerun fail").await, "it failed");
    assert_eq!(console.run("ran").await, "Some((5, 0, false))");
    assert_eq!(
        run(&mut ann, "each @a[name=Ann] whoami").await,
        [message("minecraft:player at 0.5 64.0 0.5 in orewyn:lobby")]
    );
    for (function, result) in [("ran", 9), ("ordered", 1), ("failed", 0)] {
        assert_eq!(
            console.run(&format!("function t:{function}")).await,
            format!("Running function t:{function}\nFunction t:{function} returned {result}"),
        );
    }
    // A line that a player's command runs has the level of a function at most.
    run(&mut ann, "each @a[name=Ann] kick Ann").await;
    assert_eq!(run(&mut ann, "msg Ann hi").await.len(), 1);
    // Bounded, and the instance goes on.
    console.run("forever").await;
    assert_eq!(console.run("ran").await, "Some((5, 1, true))");
    instance.shutdown().await;
}
