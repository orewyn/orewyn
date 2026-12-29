//! `host:views` (ADR-0578): the view of the instance that a plugin reads.

use crate::common::clock::{count_ticks, hurry};
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};

use crate::common::{flat, logs, plugins};

/// The first log line from `from` on that has `what`.
async fn said(from: usize, what: &str) -> String {
    for _ in 0..1000 {
        if let Some(line) = logs::lines()[from..].iter().find(|l| l.contains(what)) {
            return line.clone();
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the log never said `{what}`: {:#?}", logs::lines());
}

/// Sends `views <what>` and returns the line that starts its answer.
async fn ask(instance: &Instance, what: &str, answer: &str) -> String {
    let from = logs::lines().len();
    instance.command(&format!("views {what}"));
    said(from, answer).await
}

/// The block and the view number of a line `…: block Some(1) in view 7`.
fn read(line: &str) -> (String, u64) {
    let (_, rest) = line.split_once("block ").unwrap();
    let (block, rest) = rest.split_once(" in view ").unwrap();
    let number: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (block.to_owned(), number.parse().unwrap())
}

#[tokio::test]
async fn a_plugin_reads_one_view_waits_for_its_write_and_keeps_a_view() {
    hurry();
    logs::capture();
    let dir = plugins::package_of("orewyn_test_views");
    let world = "[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n";
    let config = plugins::config(&dir, world);
    let providers = WorldProviders::default().generator("test:flat", flat::flat());
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    instance.command("views load");
    let mut air = read(&ask(&instance, "look", "look: ").await);
    for _ in 0..500 {
        if air.0 != "None" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        air = read(&ask(&instance, "look", "look: ").await);
    }

    assert_ne!(air.0, "None", "the chunk never loaded");

    // The write does not show in the call that made it, and shows once a view has it.
    let from = logs::lines().len();
    instance.command("views write");
    assert_eq!(read(&said(from, "asked: ").await).0, air.0);
    let applied = said(from, "applied, ").await;
    assert!(applied.contains("newer true"), "{applied}");
    let stone = read(&applied).0;
    assert_ne!(stone, air.0);

    // A kept view holds while the world changes over more than 100 ticks.
    let kept = read(&ask(&instance, "keep", "kept: ").await);
    assert_eq!(kept.0, stone);
    let began = instance.kernel_stats().ticks();
    instance.command("views flip");
    while instance.kernel_stats().ticks() < began + 101 {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    instance.command("views flip");
    assert_eq!(read(&ask(&instance, "look", "look: ").await), kept);
    let latest = read(&ask(&instance, "latest", "latest: ").await);
    assert!(latest.1 > kept.1, "{latest:?}");
    instance.shutdown().await;
}
