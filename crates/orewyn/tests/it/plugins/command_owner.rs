//! Only the plugin of a command that waits adds to its answer and sets its result.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::clients::only_in;
use common::plugins;
use common::rcon::Rcon;
use common::worlds::{join, seen};

const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

#[tokio::test]
async fn another_plugin_cannot_answer_a_waiting_rcon_command() {
    let packages = plugins::packages_of(&["orewyn_test_clients", "orewyn_test_command_values"]);
    let instance = plugins::start(&only_in(packages, "test:commands"), RCON).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 500).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());

    // `each` of test:commands waits while `flood` of test:values runs, and `flood` names
    // every number up to 50. Only the number of its own command takes what it says.
    let answer = admin.run("each Ann flood 50").await;
    assert_eq!(answer.matches("intruder").count(), 1, "{answer}");

    // The result of `each` stays its own, not the 77 that `flood` gave every number.
    admin.run("rerun each Ann flood 50").await;
    assert_eq!(admin.run("ran").await, "Some((5, 1, true))");
    instance.shutdown().await;
}
