//! A plugin runs the hooks of its own blocks inside a change, in vanilla's order
//! ([ADR-3572](../../../../../docs/adr/ADR-3572-a-plugin-runs-its-own-hooks-inside-a-set.md)).

use orewyn::tools::testclient::TestClient;

use super::cut::start;
use crate::common::clock;
use crate::common::logs;
use crate::common::movement::PATIENCE;
use crate::common::plugins::{Dir, stage};
use crate::common::scene;
use crate::common::worlds::seen;

/// `test:crops` with these claims.
fn crops(claims: &str) -> Dir {
    let manifest = format!(
        "id = \"test:crops\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:blocks/write\", \"host:log/write\", \"host:players/state\", \"host:display/write\", \"host:progress/write\"]\n\
         [events.\"orewyn:block/grow\"]\nsets = [\"cancel\"]\n[blocks]\n{claims}"
    );
    scene::add(stage(&[("orewyn_test_crops", &[manifest])]))
}

/// The lines of the log that hold one of `want`, as those parts.
fn said(want: &[&'static str]) -> Vec<&'static str> {
    logs::lines()
        .iter()
        .filter_map(|line| want.iter().copied().find(|w| line.contains(w)))
        .collect()
}

/// Waits until the log says as much as `want`, and checks that it says `want`.
async fn says(ann: &mut TestClient, want: &[&'static str]) {
    let deadline = clock::now() + PATIENCE;
    while said(want).len() < want.len() {
        assert!(clock::now() < deadline, "{:#?}", logs::lines());
        seen(ann, 100).await;
    }
    assert_eq!(said(want)[..want.len()], *want);
}

#[tokio::test]
async fn two_observers_of_a_plugin_pulse_in_turn_as_vanillas_do() {
    let dir = crops("\"minecraft:observer\" = [\"scheduled-tick\", \"shape\"]\n");
    let (instance, mut ann) = start(&dir, Vec::new()).await;
    scene::block(&instance, [0, 72, 1], "observer[facing=north]");
    scene::block(&instance, [0, 72, 0], "observer[facing=south]");
    // As vanilla records it: the one in front turns on, then the other turns on before the
    // one in front turns off in the same tick, and later turns off alone.
    let front = "crops turns the observer north";
    let back = "crops turns the observer south";
    let turn = [front, back, front, back];
    says(&mut ann, &[turn, turn, turn].concat()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn hooks_of_placed_and_removed_blocks_run_before_the_set_returns() {
    let dir = crops(
        "\"minecraft:target\" = [\"placing\"]\n\"minecraft:lodestone\" = [\"placing\", \"removing\"]\n",
    );
    let (instance, mut ann) = start(&dir, Vec::new()).await;
    scene::block(&instance, [0, 70, 0], "target");
    let want = [
        "crops placed a lodestone at 71",
        "crops placed a lodestone at 72",
        "crops set minecraft:lodestone at 72",
        "crops set minecraft:lodestone at 71",
        "crops removed a lodestone at 71",
        "crops set minecraft:air at 71",
    ];
    says(&mut ann, &want).await;
    instance.shutdown().await;
}
