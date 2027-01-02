//! A panda run by the plugin of a world's mobs (`test:herd`): a client sees it start to sit,
//! roll, sneeze, lie on its back and eat, and stop again, and sees the genes of its data.

use crate::common::scene;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::{started, value};
use crate::mobs_hurt::{next, spawned};

/// The indices of the eat counter, the two genes and the flags.
const EATING: u8 = 20;
const MAIN_GENE: u8 = 21;
const HIDDEN_GENE: u8 = 22;
const FLAGS: u8 = 23;
/// Sneezing, rolling, sitting and on its back.
const ALL_FLAGS: i8 = 0x1e;
/// The numbers of the playful and the weak gene.
const PLAYFUL: i8 = 3;
const WEAK: i8 = 5;

/// Whether `seen` last shows the panda `mob` with these flags and this eat counter.
fn shows(seen: &[Other], mob: i32, flags: i8, counter: i32) -> bool {
    matches!(
        value(seen, mob, FLAGS),
        Some(EntityDataValue::Byte { value }) if *value == flags
    ) && matches!(
        value(seen, mob, EATING),
        Some(EntityDataValue::Int { value }) if value.0 == counter
    )
}

#[tokio::test]
async fn a_panda_starts_and_stops_what_the_plugin_says_and_shows_its_genes() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::summon(
        &instance,
        "panda",
        [1.5, 63.0, 2.5],
        "{MainGene:\"playful\",HiddenGene:\"weak\"}",
    );
    let mut seen = next(&mut ann, |s| !spawned(s, "panda").is_empty()).await;
    let panda = spawned(&seen, "panda")[0];
    for (item, flags, counter) in [("feather", ALL_FLAGS, 1), ("bone", 0, 0)] {
        scene::clear(&instance, "Ann");
        scene::stack(&instance, "Ann", item);
        let before = seen.clone();
        let all = |got: &[Other]| [before.as_slice(), got].concat();
        seen.extend(next(&mut ann, |got| shows(&all(got), panda, flags, counter)).await);
    }
    for (index, gene) in [(MAIN_GENE, PLAYFUL), (HIDDEN_GENE, WEAK)] {
        let told = value(&seen, panda, index);
        assert!(
            matches!(told, Some(EntityDataValue::Byte { value }) if *value == gene),
            "{index}: {told:?}"
        );
    }
    instance.shutdown().await;
}
