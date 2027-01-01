//! Block based tests of a data pack: their blocks start, log, fail and pass them, and a
//! structure that an operator saves is what the next run places.

use crate::common::folders::pack_meta;
use crate::common::scene;
use std::path::{Path, PathBuf};

use crate::common;

pub(crate) mod screen;

use common::answers::until_client;
use common::building::{joined, passes, place, seen_until_ack, state, state_of, world};
use common::lists::Lists;
use common::worlds::message;
use orewyn::instance::Instance;
use orewyn::model::{Structure, StructureBlock};
use orewyn::storage::anvil::{read_structure, write_structure};
use orewyn::tools::testclient::protocol::generated::types::TestInstanceAction;
use orewyn::tools::testclient::protocol::{Nbt, NbtCompound};
use orewyn::tools::testclient::{Seen, TestClient};
use screen::{send, through};

/// The test instance block, above the block of `[1, 62, 2]`.
pub(crate) const AT: [i32; 3] = [1, 63, 2];

pub(crate) fn block(pos: [i32; 3], name: &str, properties: &[(&str, &str)]) -> StructureBlock {
    let owned = |p: &(&str, &str)| (p.0.to_owned(), p.1.to_owned());
    StructureBlock {
        pos,
        name: format!("minecraft:{name}").into(),
        properties: properties.iter().map(owned).collect(),
        nbt: None,
    }
}

/// A test block with the block entity that holds its message.
fn test_block(pos: [i32; 3], mode: &str, message: &str) -> StructureBlock {
    let string = |v: &str| Nbt::String(v.to_owned());
    let nbt = NbtCompound::default()
        .with("id", string("minecraft:test_block"))
        .with("mode", string(mode))
        .with("message", string(message));
    let mut bytes = Vec::new();
    orewyn::tools::testclient::protocol::Encode::encode(&nbt, &mut bytes);
    StructureBlock {
        nbt: Some(bytes),
        ..block(pos, "test_block", &[("mode", mode)])
    }
}

/// A start block and, on a floor, a wire that leads from it to a test block of `mode`.
pub(crate) fn wired(mode: &str, message: &str) -> Structure {
    let mut blocks = vec![
        test_block([0, 1, 0], "start", ""),
        block(
            [1, 1, 0],
            "redstone_wire",
            &[("east", "side"), ("west", "side")],
        ),
        test_block([2, 1, 0], mode, message),
    ];
    blocks.extend((0..3).map(|x| block([x, 0, 0], "stone", &[])));
    Structure {
        size: [3, 2, 1],
        entities: Vec::new(),
        blocks,
    }
}

/// Writes the pack's test `acme:<name>`, which may take 5 ticks, and its structure.
pub(crate) fn pack(folder: &Path, name: &str, structure: Option<&Structure>) {
    pack_meta(folder, "tests");
    let data = folder.join("datapacks/tests/data/acme");
    std::fs::create_dir_all(data.join("test_instance")).unwrap();
    let json = format!(
        r#"{{"type":"minecraft:block_based","environment":"minecraft:default",
        "structure":"acme:{name}","max_ticks":5}}"#
    );
    std::fs::write(data.join(format!("test_instance/{name}.json")), json).unwrap();
    if let Some(structure) = structure {
        let path = data.join(format!("structure/{name}.nbt"));
        write_structure(&path, structure, 1).unwrap();
    }
}

/// A creative world kept in a folder, with Ann, an operator, and a test instance block.
pub(crate) async fn placed(
    name: &str,
    prepare: impl FnOnce(&Path),
) -> (Instance, TestClient, PathBuf) {
    let folder = std::env::temp_dir().join(format!("orewyn-{name}-world-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    prepare(&folder);
    let lists = Lists::new(name);
    let extra = lists.toml() + &world("creative", 0.5, Some(&folder));
    let instance = scene::start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "test_instance_block", [1, 62, 2], 1).await;
    seen_until_ack(&mut ann, 1).await;
    (instance, ann, folder)
}

/// Whether a run is over: its test passed or failed, or there was none to run.
fn over(s: &Seen) -> bool {
    let told = |m: &str| {
        m.contains(" passed!") || m.contains(" failed!") || m.contains("instance_block.error")
    };
    matches!(s, Seen::Message(m) if told(m))
}

pub(crate) async fn run(client: &mut TestClient, test: &str) -> Vec<Seen> {
    send(client, TestInstanceAction::Run, test, [0; 3]).await;
    through(client, over).await
}

pub(crate) fn starting(test: &str) -> Seen {
    message(&format!("test_instance_block.starting({test})"))
}

#[tokio::test]
async fn an_accept_block_that_a_wire_powers_passes_the_test() {
    let (instance, mut ann, _) = placed("block-pass", |f| {
        pack(f, "pass", Some(&wired("accept", "")));
    })
    .await;
    send(&mut ann, TestInstanceAction::Query, "acme:pass", [0; 3]).await;
    let asked = through(&mut ann, |s| matches!(s, Seen::TestStatus(..))).await;
    let [Seen::TestStatus(description, size)] = asked.as_slice() else {
        panic!("{asked:?}");
    };
    assert!(description.contains("block_based"), "{description}");
    assert_eq!(*size, Some([3, 2, 1]));

    let got = run(&mut ann, "acme:pass").await;
    let passed = message("[green]acme:pass passed! (0ms / 0gameticks)");
    assert_eq!(got, [starting("acme:pass"), passed]);
    // The structure is a step up and to the south of the block.
    let start_block = state_of("test_block[mode=start]");
    passes(&mut ann, [1, 65, 3], "test_block[mode=start]").await;
    passes(&mut ann, [2, 64, 3], "stone").await;
    assert_eq!(ann.block_at(1, 65, 3), start_block);
    assert_eq!(ann.block_at(2, 64, 3), state("stone"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_fail_block_fails_with_its_message_and_a_log_block_only_logs() {
    let (instance, mut ann, _) = placed("block-fail", |f| {
        pack(f, "fail", Some(&wired("fail", "it broke")));
        pack(f, "log", Some(&wired("log", "was here")));
    })
    .await;
    // No accept block is there, which vanilla checks before the fail blocks.
    let got = run(&mut ann, "acme:fail").await;
    let failed = message("[red]acme:fail failed! Test structure missing Accept block on tick 0");
    assert_eq!(got, [starting("acme:fail"), failed]);

    let mut structure = wired("fail", "it broke");
    structure.size = [3, 2, 3];
    structure.blocks.push(test_block([0, 1, 2], "accept", ""));
    let mut logging = wired("log", "was here");
    logging.size = [3, 2, 3];
    logging.blocks.push(test_block([0, 1, 2], "accept", ""));
    instance.shutdown().await;

    let (instance, mut ann, _) = placed("block-fail-both", |f| {
        pack(f, "fail", Some(&structure));
        pack(f, "log", Some(&logging));
    })
    .await;
    let got = run(&mut ann, "acme:fail").await;
    let failed = message("[red]acme:fail failed! it broke on tick 0");
    assert_eq!(got, [starting("acme:fail"), failed]);
    let got = run(&mut ann, "acme:log").await;
    let timeout = message("[red]acme:log failed! Didn't succeed or fail within 5 ticks");
    assert_eq!(got, [starting("acme:log"), timeout]);
    let logged = common::logs::lines();
    assert!(logged.iter().any(|l| l.contains("was here")), "{logged:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_saved_structure_is_what_the_next_run_places() {
    let (instance, mut ann, folder) = placed("block-save", |f| pack(f, "saved", None)).await;
    let error = run(&mut ann, "acme:saved").await;
    let missing = message("test_instance_block.error.no_test_structure(1,63,2)");
    assert_eq!(error, [missing]);

    // Stone goes into the box, which starts at [1, 64, 3].
    place(&mut ann, "stone", [1, 62, 3], 2).await;
    place(&mut ann, "stone", [1, 63, 3], 3).await;
    seen_until_ack(&mut ann, 3).await;
    passes(&mut ann, [1, 64, 3], "stone").await;
    let file = folder.join("generated/acme/structure/saved.nbt");
    send(&mut ann, TestInstanceAction::Save, "acme:saved", [2, 1, 1]).await;
    until_client(&mut ann, |_| file.exists()).await;
    assert_eq!(screen::rest(&mut ann).await, []);
    let saved = read_structure(&file).unwrap();
    assert_eq!(saved.size, [2, 1, 1]);
    assert_eq!(saved.blocks, [block([0, 0, 0], "stone", &[])]);

    let got = run(&mut ann, "acme:saved").await;
    let failed = message("[red]acme:saved failed! Test structure missing Start block on tick 0");
    assert_eq!(got, [starting("acme:saved"), failed]);
    assert_eq!(ann.block_at(1, 64, 3), state("stone"));
    instance.shutdown().await;
}
