//! `host:database`: a plugin migrates its tables, and instances that share the
//! database see each other's rows.

use crate::common;

use common::movement::PATIENCE;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, messages_until};
use orewyn::instance::Instance;

/// Joins as `name` and waits for the plugin to tell them `count`: it answers only after it
/// has written the visit, which takes as long as the disk of the test machine does.
pub(crate) async fn visit(instance: &Instance, name: &str, count: &str) {
    let (mut client, _) = join(instance, name).await;
    let said = messages_until(&mut client, count, PATIENCE).await;
    assert_eq!(said.last().map(String::as_str), Some(count), "{said:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn two_instances_count_their_visitors_in_one_database() {
    let shared = std::env::temp_dir().join(format!("orewyn-visits-{}.db", std::process::id()));
    let extra = format!(
        "{TWO_WORLDS}[database]\nurl = \"sqlite:{}\"\n",
        shared.display()
    );
    let dir = plugins::package_of("orewyn_test_database");
    let first = plugins::start(&dir, &extra).await;
    let second = plugins::start(&dir, &extra).await;
    visit(&first, "Ann", "visit 1").await;
    visit(&second, "Bob", "visit 2").await;
    std::fs::remove_file(shared).unwrap();
}
