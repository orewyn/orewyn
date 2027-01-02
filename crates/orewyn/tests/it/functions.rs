//! The functions of a world's data packs, with vanilla 26.4.1's answers.

use std::path::Path;

mod level;

use crate::common;

use crate::common::scene::start;
use common::answers::{answered, up_to_now};
use common::building::{joined, passes, world};
use common::folders::pack_meta;
use common::lists::Lists;
use common::logs;
use common::rcon::Rcon;
use common::worlds::message;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

const FUNCTIONS: [(&str, &str); 17] = [
    ("plain", "say plain"),
    ("one", "# the value\nsay one\nreturn 7\nsay not"),
    ("fail", "return fail\nsay not"),
    ("over", "return run function t:one\nsay not"),
    ("silent", "return run function t:plain\nsay not"),
    ("outer", "function t:silent\nsay after"),
    ("count", "return run execute if entity @a"),
    ("greet", "$say hello $(who) $(n)"),
    ("calls", "function t:greet {who:\"Bob\",n:1.5d}\nsay after"),
    ("lost", "function t:greet {who:\"Bob\"}\nsay after"),
    (
        "none",
        "return run execute if entity @e[type=pig] run say hi\nsay not",
    ),
    ("inner", "return run execute run return run say x"),
    ("outside", "function t:inner\nsay after"),
    ("round", "say round\nfunction t:round"),
    ("fan", "execute as @a run function t:plain\nsay done"),
    ("broken", "say ok\nnot_a_command"),
    ("long", "say a \\\n  b"),
];

/// A data pack `datapacks/tests` in `folder`.
fn pack(folder: &Path) {
    pack_meta(folder, "tests");
    let root = folder.join("datapacks/tests/data");
    let write = |path: String, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    for (name, text) in FUNCTIONS {
        write(format!("t/function/{name}.mcfunction"), text);
    }
    write(
        "t/function/setup.mcfunction".to_owned(),
        "gamerule max_command_forks 1234",
    );
    write(
        "t/function/build.mcfunction".to_owned(),
        "setblock 0 66 0 stone",
    );
    let tag = |values: &str| format!("{{\"values\":[{values}]}}");
    write(
        "t/tags/function/all.json".to_owned(),
        &tag("\"t:plain\",\"t:one\",\"t:long\""),
    );
    write(
        "t/tags/function/gap.json".to_owned(),
        &tag("\"t:plain\",\"t:gone\""),
    );
    write(
        "minecraft/tags/function/load.json".to_owned(),
        &tag("\"t:setup\""),
    );
    write(
        "minecraft/tags/function/tick.json".to_owned(),
        &tag("\"t:build\""),
    );
}

async fn served(folder: &Path, name: &str) -> (Instance, TestClient, Rcon) {
    pack(folder);
    let lists = Lists::new(name);
    // Ann starts as no operator, so she hears only what a command says to everyone.
    lists.write("ops.json", "[]");
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let extra = lists.toml() + &world("creative", 0.5, Some(folder)) + rcon;
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    up_to_now(&instance, &mut ann).await;
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    (instance, ann, console)
}

/// What the console is told, and what the player hears then.
async fn run(
    instance: &Instance,
    console: &mut Rcon,
    ann: &mut TestClient,
    line: &str,
) -> (String, Vec<Seen>) {
    let answer = console.run(line).await;
    let mut heard = up_to_now(instance, ann).await;
    heard.retain(|s| matches!(s, Seen::Message(_)));
    (answer, heard)
}

fn said(lines: &[&str]) -> Vec<Seen> {
    lines
        .iter()
        .map(|l| message(&format!("[Rcon] {l}")))
        .collect()
}

/// A line, what its sender is told, and what everyone hears.
const CASES: &[(&str, &str, &[&str])] = &[
    ("function t:plain", "Running function t:plain", &["plain"]),
    (
        "function t:one",
        "Running function t:one\nFunction t:one returned 7",
        &["one"],
    ),
    (
        "function t:fail",
        "Running function t:fail\nFunction t:fail returned 0",
        &[],
    ),
    (
        "function t:over",
        "Running function t:over\nFunction t:over returned 7",
        &["one"],
    ),
    (
        "function t:silent",
        "Running function t:silent\nFunction t:silent returned 0",
        &["plain"],
    ),
    (
        "function t:none",
        "Running function t:none\nFunction t:none returned 0",
        &[],
    ),
    (
        "function t:outside",
        "Running function t:outside",
        &["x", "after"],
    ),
    (
        "function t:outer",
        "Running function t:outer",
        &["plain", "after"],
    ),
    (
        "function t:count",
        "Running function t:count\nFunction t:count returned 1",
        &[],
    ),
    (
        "function t:calls",
        "Running function t:calls",
        &["hello Bob 1.5", "after"],
    ),
    ("function t:lost", "Running function t:lost", &["after"]),
    (
        "function t:greet {who:\"x y\",n:3L}",
        "Running function t:greet",
        &["hello x y 3"],
    ),
    (
        "function t:greet",
        "Failed to instantiate function t:greet: Missing arguments to function t:greet",
        &[],
    ),
    (
        "function #t:all",
        "Running functions t:plain, t:one, t:long\nFunction t:one returned 7",
        &["plain", "one", "a b"],
    ),
    ("function #t:gap", "Unknown function tag 't:gap'", &[]),
    ("function t:broken", "Unknown function 't:broken'", &[]),
    ("execute if function t:one run say yes", "", &["one", "yes"]),
    ("execute if function t:plain run say yes", "", &["plain"]),
    ("execute unless function t:fail run say no", "", &["no"]),
    (
        "execute if function #t:all run say tag",
        "",
        &["plain", "one", "tag"],
    ),
    ("return run say top", "", &["top"]),
    ("return 3", "", &[]),
];

#[tokio::test]
async fn functions_run_return_and_take_macros() {
    let folder = tempfile::tempdir().unwrap();
    let (instance, mut ann, mut console) = served(folder.path(), "functions").await;
    for &(line, answer, heard) in CASES {
        let (got, chat) = run(&instance, &mut console, &mut ann, line).await;
        // Who a function speaks as is who called it.
        assert_eq!((got.as_str(), chat), (answer, said(heard)), "{line}");
    }
    // `execute as` makes the function speak as the one it runs as.
    let (_, chat) = run(&instance, &mut console, &mut ann, "function t:fan").await;
    assert_eq!(chat, [message("[Ann] plain"), message("[Rcon] done")]);
    assert!(logs::has_line(&[
        "a function is left out",
        "minecraft.function.id=t:broken"
    ]));
    instance.shutdown().await;
}

#[tokio::test]
async fn load_and_tick_run_and_the_sequence_limit_ends_a_runaway() {
    let folder = tempfile::tempdir().unwrap();
    let (instance, mut ann, mut console) = served(folder.path(), "functions-tick").await;
    let got = console.run("gamerule max_command_forks").await;
    assert_eq!(
        got,
        "Gamerule minecraft:max_command_forks is currently set to: 1234"
    );
    passes(&mut ann, [0, 66, 0], "stone").await;

    console.run("gamerule max_command_sequence_length 5").await;
    // The call, `say`, the next call, `say`, the next call.
    let (_, chat) = run(&instance, &mut console, &mut ann, "function t:round").await;
    assert_eq!(chat, said(&["round", "round"]));

    // A player who is an operator calls one as themselves.
    assert_eq!(
        answered(&mut ann, "function t:plain").await,
        [message("Unknown or incomplete command: function")]
    );
    console.run("op Ann").await;
    console
        .run("gamerule max_command_sequence_length 100")
        .await;
    up_to_now(&instance, &mut ann).await;
    let mut got = answered(&mut ann, "function t:plain").await;
    got.retain(|s| matches!(s, Seen::Message(_)));
    assert_eq!(
        got,
        [message("Running function t:plain"), message("[Ann] plain")]
    );
    instance.shutdown().await;
}
