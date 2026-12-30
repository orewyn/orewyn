//! A plugin in use whose package is removed keeps what runs.

use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};

use super::world;
use crate::common::clock;
use crate::common::clock::count_ticks;
use crate::common::{logs, plugins};

#[tokio::test]
async fn new_limits_for_a_removed_package_in_use_wait_for_the_next_start() {
    logs::capture();
    let area = tempfile::tempdir().unwrap();
    let packages = ["orewyn_test_faulty", "orewyn_test_status"];
    let mut dir = plugins::packages_of(&packages).toggle("test:status", false);
    let file = area.path().join("orewyn.toml");
    let mut extra = world(area.path());
    extra.push_str("[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\nbudget-ms = 49\n");
    std::fs::write(&file, plugins::config_text(&dir, &extra)).unwrap();
    let config = plugins::load(&file);
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .inspect(count_ticks)
        .unwrap();
    let from = logs::lines().len();
    // Its bytes are gone, so no new copy of it can start.
    std::fs::remove_file(dir.path.join("orewyn_test_faulty.wasm")).unwrap();
    // One write of the config asks for the new limits and for a second plugin, whose start
    // shows that the set went through.
    let raise = "raise-limits = true\n".to_owned();
    dir.extra.push(("test:faulty".to_owned(), raise));
    dir.toggles.clear();
    std::fs::write(&file, plugins::config_text(&dir, &extra)).unwrap();
    let applied = ["reload applied", "test:status"];
    let refused = ["reload refused"];
    for _ in 0..1200 {
        if logs::has_line_since(from, &applied) || logs::has_line_since(from, &refused) {
            break;
        }
        clock::sleep(Duration::from_millis(50)).await;
    }
    assert!(logs::has_line_since(from, &applied), "{:#?}", logs::lines());
    assert!(
        !logs::has_line_since(from, &refused),
        "{:#?}",
        logs::lines()
    );
    instance.shutdown().await;
}
