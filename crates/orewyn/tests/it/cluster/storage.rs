//! The storage of a service instance: epochs, and a kill at any point.

use std::io::{BufRead as _, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use orewyn::config::ServiceSettings;
use orewyn::instance::{Claim, ServiceStorage, WriteId, open_service_storage};
use orewyn::plugin::contracts::generated::orewyn_service_storage_api::INFO;

async fn open(path: &Path) -> Arc<dyn ServiceStorage> {
    let settings = ServiceSettings {
        storage: "sqlite:storage".to_owned(),
        path: path.to_owned(),
    };
    open_service_storage(&settings).await.unwrap()
}

/// Write `seq` of one outbox, whose earlier ones may all be repeated.
const fn nth(seq: u64) -> WriteId<'static> {
    WriteId {
        writer: "game-1/a",
        seq,
        oldest: 1,
    }
}

#[tokio::test]
async fn an_older_epoch_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("service.db");
    let storage = open(&path).await;
    assert_eq!(storage.get("a").await.unwrap(), None);
    assert!(storage.put(nth(1), "a", 2, b"two").await.unwrap());
    assert!(!storage.put(nth(2), "a", 1, b"one").await.unwrap());
    assert!(storage.put(nth(3), "a", 3, b"").await.is_err());
    storage.close().await.unwrap();
    let storage = open(&path).await;
    assert_eq!(storage.get("a").await.unwrap().unwrap(), b"two");
}

#[tokio::test]
async fn a_repeated_write_has_no_effect_and_the_same_answer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("service.db");
    let storage = open(&path).await;
    assert!(storage.put(nth(1), "a", 2, b"two").await.unwrap());
    assert!(!storage.put(nth(2), "a", 1, b"one").await.unwrap());
    assert!(storage.put(nth(3), "a", 2, b"new").await.unwrap());
    storage.close().await.unwrap();

    // Also after a restart of the service.
    let storage = open(&path).await;
    assert!(storage.put(nth(1), "a", 2, b"two").await.unwrap());
    assert!(!storage.put(nth(2), "a", 1, b"one").await.unwrap());
    assert_eq!(storage.get("a").await.unwrap().unwrap(), b"new");
    // Another outbox has numbers of its own.
    let other = WriteId {
        writer: "game-2/b",
        seq: 1,
        oldest: 1,
    };
    assert!(storage.put(other, "a", 2, b"other").await.unwrap());
    assert_eq!(storage.get("a").await.unwrap().unwrap(), b"other");
}

/// The value of a round: its number, then filler that shows a torn write.
fn value(round: u64) -> Vec<u8> {
    let filler = 1_000 + usize::try_from(round % 9).unwrap() * 3_000;
    let mut value = round.to_le_bytes().to_vec();
    value.resize(8 + filler, round.to_le_bytes()[0]);
    value
}

/// Run as a child: rewrites four keys over and over, and names each round that is written.
#[tokio::test]
#[allow(clippy::print_stdout, reason = "the parent reads the rounds")]
async fn writer() {
    let Ok(path) = std::env::var("OREWYN_CRASH_STORAGE") else {
        return;
    };
    let storage = open(Path::new(&path)).await;
    for round in 1..u64::MAX {
        let key = format!("player-{}", round % 4);
        let written = storage.put(nth(round), &key, round, &value(round)).await;
        assert!(written.unwrap());
        println!("wrote {round}");
    }
}

/// Kills a writer after `delay` and answers the last round it named.
fn killed_writer(path: &Path, delay: u64) -> u64 {
    let module = module_path!()
        .split_once("::")
        .map_or("", |(_, module)| module);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([&format!("{module}::writer"), "--exact", "--nocapture"])
        .env("OREWYN_CRASH_STORAGE", path)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    let mut rounds = out
        .lines()
        .map(Result::unwrap)
        .filter_map(|line| line.rsplit_once("wrote ")?.1.parse::<u64>().ok());
    let mut last = rounds.next().unwrap();
    // The pipe is read while the writer runs, so that it never waits for room.
    let killer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(delay));
        child.kill().unwrap();
        child.wait().unwrap();
    });
    for round in rounds {
        last = round;
    }
    killer.join().unwrap();
    last
}

#[tokio::test]
async fn a_killed_writer_loses_no_written_value() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("service.db");
    for delay in [0, 20, 50, 90, 140] {
        // Each run starts again at round 1, so a new file for each.
        let path = path.with_extension(format!("{delay}"));
        let last = killed_writer(&path, delay);
        let storage = open(&path).await;
        for key in 0..4 {
            let Some(found) = storage.get(&format!("player-{key}")).await.unwrap() else {
                let written = (1..=last).any(|r| r % 4 == key);
                assert!(!written, "player-{key} is gone after round {last}");
                continue;
            };
            let round = u64::from_le_bytes(found[..8].try_into().unwrap());
            assert!(found == value(round), "player-{key} is torn");
            let written = (1..=last).rev().find(|r| r % 4 == key).unwrap_or(0);
            assert!(
                round >= written,
                "player-{key} is at {round}, not {written}"
            );
        }
        storage.close().await.unwrap();
    }
}

#[tokio::test]
async fn a_hold_and_its_epoch_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("service.db");
    let storage = open(&path).await;
    let nobody = |_: &str| false;
    let claim = storage.claim("a", "game-1", &nobody).await.unwrap();
    let Claim::Taken { epoch, value: None } = claim else {
        panic!("{claim:?}");
    };
    assert_eq!(storage.get("a").await.unwrap(), None);
    storage.close().await.unwrap();

    let storage = open(&path).await;
    let held = storage.claim("a", "game-2", &nobody).await.unwrap();
    assert!(matches!(held, Claim::Held { .. }), "{held:?}");
    assert!(storage.release(nth(1), "a", epoch).await.unwrap());
    // A repeated release does not end a later hold.
    let claim = storage.claim("a", "game-2", &nobody).await.unwrap();
    assert!(matches!(claim, Claim::Taken { epoch: next, .. } if next > epoch));
    assert!(storage.release(nth(1), "a", epoch).await.unwrap());
    let held = storage.claim("a", "game-1", &nobody).await.unwrap();
    assert!(matches!(held, Claim::Held { .. }), "{held:?}");
}

/// A provider in another language sees only the WIT, so it must not lack a call.
#[test]
fn the_contract_has_every_call_of_the_native_trait() {
    let native = include_str!("../../../src/instance/cluster/service/storage.rs");
    let (_, of_trait) = native.split_once("pub trait ServiceStorage").unwrap();
    let (of_trait, _) = of_trait.split_once("\n}").unwrap();
    let contract: Vec<&str> = INFO.functions.iter().map(|(name, _)| *name).collect();
    let calls = of_trait
        .lines()
        .filter_map(|line| line.strip_prefix("    fn "))
        .filter_map(|line| line.split(['<', '(']).next());
    let missing: Vec<&str> = calls.filter(|call| !contract.contains(call)).collect();
    assert!(!contract.is_empty() && missing.is_empty(), "{missing:?}");
}
