//! The block cases that vanilla recorded, each played on an instance of its own by a creative
//! client. The cases and recordings are in `orewyn-vanilla/tests/blocks`; the recorder is
//! `crates/orewyn/java/BlockOracle.java` ([ADR 0520](../../../../docs/adr/0520-block-cases-are-recorded-from-vanilla.md)).
//! A new case is one JSON file and its recording.

mod case;
mod play;
mod player;
mod setup;

use std::path::PathBuf;
use std::sync::Arc;

use orewyn::vanilla::worldgen::features::StateRegistry;
use tokio::task::JoinSet;

/// Cases that run at once.
const AT_ONCE: usize = 4;

fn tests() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../orewyn-vanilla/tests/blocks")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_block_case_matches_vanilla() {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let states = Arc::new(StateRegistry::load(&data).unwrap());
    let mut names: Vec<_> = std::fs::read_dir(tests().join("cases"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert!(!names.is_empty());
    let mut running = JoinSet::new();
    let mut wrong = Vec::new();
    for name in names {
        if running.len() == AT_ONCE {
            wrong.extend(running.join_next().await.unwrap().unwrap());
        }
        let states = Arc::clone(&states);
        running.spawn(async move {
            let case = case::Case::read(&tests(), &name, &states);
            let found = play::play(&case, &states).await;
            found
                .into_iter()
                .map(move |f| format!("{name}: {f}"))
                .collect::<Vec<_>>()
        });
    }
    while let Some(done) = running.join_next().await {
        wrong.extend(done.unwrap());
    }
    wrong.sort();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
