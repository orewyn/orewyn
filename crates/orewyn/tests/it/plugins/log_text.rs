//! The text of a plugin in the instance's own log lines is cut and limited.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::rcon::Rcon;
use common::{logs, plugins};

const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

#[tokio::test]
async fn what_a_command_says_it_changed_is_cut_and_limited_in_the_log() {
    logs::capture();
    let packages = plugins::packages_of(&["orewyn_test_command_values"]);
    let instance = plugins::start(&packages, RCON).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());

    // Each call writes a report twice, for the console and for the operators. A call that
    // made them all would pass its deadline.
    for _ in 0..12 {
        admin.run("brag 50").await;
    }
    let limited = || logs::has_line(&["test:values", "too many log lines"]);
    tokio::time::timeout(Duration::from_secs(30), async {
        while !limited() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the lines over the limit are told");

    let said: Vec<String> = logs::lines()
        .into_iter()
        .filter(|l| l.contains("brag brag"))
        .collect();
    // 1,000 lines of 10 seconds, each at most 4 KiB of the plugin's text.
    assert_eq!(said.len(), 1000);
    assert!(said.iter().all(|l| l.contains("[cut]") && l.len() < 4400));
    instance.shutdown().await;
}
