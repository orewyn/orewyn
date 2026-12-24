//! `host:database`: a plugin migrates its tables, and instances that share the
//! database see each other's rows.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins;
use common::worlds::{TWO_WORLDS, WORLD_SCOPE, join, message, seen};
use orewyn::instance::Instance;

async fn visit(instance: &Instance, name: &str) -> Vec<orewyn::tools::testclient::Seen> {
    let (mut client, _) = join(instance, name).await;
    seen(&mut client, 1500).await
}

#[tokio::test(flavor = "multi_thread")]
async fn two_instances_count_their_visitors_in_one_database() {
    for scope in ["", WORLD_SCOPE] {
        let shared = std::env::temp_dir().join(format!(
            "orewyn-visits-{}-{}.db",
            std::process::id(),
            scope.len()
        ));
        let extra = format!(
            "{TWO_WORLDS}[database]\nurl = \"sqlite:{}\"\n",
            shared.display()
        );
        let dir = plugins::package_of("orewyn_test_database");
        let dir = if scope.is_empty() {
            dir
        } else {
            dir.set("test:database", scope)
        };
        let first = plugins::start(&dir, &extra).await;
        let second = plugins::start(&dir, &extra).await;
        assert!(visit(&first, "Ann").await.contains(&message("visit 1")));
        assert!(visit(&second, "Bob").await.contains(&message("visit 2")));
        std::fs::remove_file(shared).unwrap();
    }
}
