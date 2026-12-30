//! What a handler sends leaves the plugin at that line: a trap does not take it back, and it
//! is applied while the handler still runs, in a call that the tick has given up.

use crate::common::clock;
use std::time::Duration;

use crate::common;
use common::logs;
use common::plugins::{self, manifest, stage, world};
use common::status::wait_for;
use common::worlds::{join, seen};
use orewyn::tools::testclient::Seen;

const WRITER: &str = "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n\
    [components]\n\"test:greeting\" = { size = 16 }\n\
    [events.\"orewyn:instance/tick\"]\n[queries.players]\nread = [\"host:player/profile\"]\nwrite = [\"test:greeting\"]\n\
    [events.\"orewyn:world/player-entered\"]\n";

const READER: &str = "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n\
    [events.\"orewyn:instance/tick\"]\n[queries.players]\nread = [\"test:greeting\"]\n\
    [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";

#[tokio::test]
async fn a_write_made_before_a_trap_is_applied() {
    let plugins = [
        manifest("test:write-and-trap", WRITER),
        manifest("test:shared/b", READER),
    ];
    let dir = stage(&[("orewyn_test_behaviors", &plugins)]);
    let instance = plugins::start(&dir, "").await;
    let _player = join(&instance, "Ann").await.0;
    wait_for(&instance, "hi Ann").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_sees_a_change_while_the_handler_that_made_it_still_runs() {
    logs::capture();
    let sleeper = world(
        "test:world-sleeper",
        "[events.defines.\"test:world-sleeper/step\"]\n",
    );
    let dir = stage(&[("orewyn_test_worlds", &[sleeper])]);
    // The tick gives the call up long before the call traps.
    let extra = "[plugin-limits]\nhard-deadline-ms = 20\nhang-deadline-ms = 8000\n";
    let instance = plugins::start(&dir, extra).await;
    let mut player = join(&instance, "Ann").await.0;
    let mut told = false;
    for _ in 0..50 {
        let got = seen(&mut player, 100).await;
        told = got
            .iter()
            .any(|s| matches!(s, Seen::Message(m) if m.contains("still asleep")));
        if told {
            break;
        }
        clock::sleep(Duration::from_millis(20)).await;
    }
    assert!(told, "the player was never told");
    assert!(
        !logs::has_line(&["trapped", "test:world-sleeper"]),
        "it was seen only after the handler ended"
    );
    instance.shutdown().await;
}
