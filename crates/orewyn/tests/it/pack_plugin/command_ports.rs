//! The calls that a plugin needs to provide `/title`, `/recipe`, `/dialog`, `/test`,
//! `/function` and `/return`.

use crate::common::recipes;
use crate::common::scene;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use crate::common::building::{item, joined};

use super::{put, started_with};
use crate::block_based_tests::{pack, wired};
use crate::common::answers::seen_until;
use crate::common::clock::{self, ticks_pass};
use crate::common::folders::pack_meta;
use crate::common::logs;
use crate::common::movement::PATIENCE;
use crate::common::setups::told;
use crate::common::worlds::{fought_until, message, none_in, until};

/// Runs `line` and gathers what the client sees until `wanted` is among it.
async fn says(client: &mut TestClient, line: &str, wanted: &Seen) -> Vec<Seen> {
    client.command(line).await.unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let heard = until(client, read, |got| got.contains(wanted)).await;
    assert!(heard.contains(wanted), "{line}: {heard:?}");
    heard
}

fn packs(world: &Path) {
    pack(world, "pass", Some(&wired("accept", "")));
    let data = world.join("datapacks/tests/data/acme");
    let test = r#"{"type":"minecraft:block_based","environment":"acme:asks",
        "structure":"acme:pass","max_ticks":20}"#;
    std::fs::write(data.join("test_instance/asks.json"), test).unwrap();
    let environment = r#"{"type":"minecraft:function","setup":"t:asks"}"#;
    std::fs::create_dir_all(data.join("test_environment")).unwrap();
    std::fs::write(data.join("test_environment/asks.json"), environment).unwrap();
    pack_meta(world, "base");
    for (name, lines) in [
        ("value", "return 7"),
        ("stop", "return 3\nscene tell @a after"),
        (
            "chain",
            "return run scene tell @a last\nscene tell @a after",
        ),
        ("outer", "function t:value\nscene tell @a next"),
        ("asks", "port-test acme:none"),
        ("deep", "say down\nfunction t:deep"),
        ("back", "say back\nreturn run function t:back"),
        ("waited", "say waited\nport-run function t:waited"),
        ("one", "say one"),
        ("quiet", "say quiet"),
        ("chained", "return run port-execute t:value"),
        ("unmet", "return run port-execute t:quiet"),
        ("many", &"function t:one\n".repeat(100)),
        ("ordered", "function t:outer\nsay last"),
    ] {
        put(
            world,
            &format!("base/data/t/function/{name}.mcfunction"),
            lines,
        );
    }
}

async fn ports(name: &str) -> (Instance, TestClient, impl Sized) {
    started_with("orewyn_test_command_ports", name, packs).await
}

#[tokio::test]
async fn a_plugin_that_takes_function_and_return_runs_functions_and_ends_them() {
    let (instance, mut ann, _folders) = ports("ports-function").await;

    for (line, told) in [
        ("function t:value", "ran 7"),
        ("function t:stop", "ran 3"),
        ("function t:none", "ran 0"),
    ] {
        says(&mut ann, &format!("port-run {line}"), &message(told)).await;
    }
    let heard = says(&mut ann, "function t:chain", &message("last")).await;
    // A `return` in a function that another calls ends the called one alone.
    let next = says(&mut ann, "function t:outer", &message("next")).await;
    let ended = says(&mut ann, "port-run function t:stop", &message("ran 3")).await;
    for got in [heard, next, ended] {
        assert!(!got.contains(&message("after")), "{got:?}");
    }
    instance.shutdown().await;
}

/// Runs `line` and counts how often the chat says `text`, until nothing more comes.
async fn count(client: &mut TestClient, line: &str, text: &str) -> usize {
    let wanted = message(&format!("[Ann] {text}"));
    let mut heard = says(client, line, &wanted).await;
    loop {
        let more = client.seen_for(Duration::from_secs(1)).await.unwrap();
        if !more.contains(&wanted) {
            return heard.iter().chain(&more).filter(|s| **s == wanted).count();
        }
        heard.extend(more);
    }
}

#[tokio::test]
async fn functions_that_run_through_a_plugin_go_as_far_as_the_sequence_limit() {
    let (instance, mut ann, _folders) = ports("ports-deep").await;

    // One function that runs 100 plugin commands, each of which runs another.
    assert_eq!(count(&mut ann, "function t:many", "one").await, 100);
    // What a called function runs comes before what follows the call.
    let order = says(&mut ann, "function t:ordered", &message("[Ann] last")).await;
    let at = |text: &str| order.iter().position(|s| *s == message(text));
    assert!(at("[Ann] next") < at("[Ann] last"), "{order:?}");

    scene::gamerule(&instance, "max_command_sequence_length", 200);
    ticks_pass(&instance, 2).await;
    for (name, text) in [("deep", "down"), ("back", "back"), ("waited", "waited")] {
        let times = count(&mut ann, &format!("function t:{name}"), text).await;
        assert!((60..200).contains(&times), "{name}: {times}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sends_title_parts_counts_recipes_and_closes_dialogs() {
    let with_recipes = |world: &Path| {
        packs(world);
        recipes::pack(world);
    };
    let (instance, mut ann, _folders) =
        started_with("orewyn_test_command_ports", "ports-screens", with_recipes).await;

    let title = Seen::Title {
        title: "Big".to_owned(),
        subtitle: "below".to_owned(),
        times: (20, 40, 5),
    };
    says(&mut ann, "port-title parts", &title).await;
    says(&mut ann, "port-title hide", &Seen::TitlesCleared(false)).await;
    says(&mut ann, "port-title reset", &Seen::TitlesCleared(true)).await;

    for (line, told) in [
        ("give minecraft:chest", "give 1"),
        ("give minecraft:chest", "give 0"),
        ("take minecraft:chest", "take 1"),
        ("take minecraft:chest", "take 0"),
    ] {
        says(&mut ann, &format!("port-recipe {line}"), &message(told)).await;
    }

    scene::dialog(&instance, "Ann", "minecraft:server_links");
    let shown = |s: &Seen| matches!(s, Seen::RegistryDialog(_));
    seen_until(&mut ann, |got| got.iter().any(shown)).await;
    says(&mut ann, "port-dialog", &Seen::DialogCleared).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_command_that_resolves_words_twice_answers_and_gives_a_result() {
    logs::capture();
    let (instance, mut ann, _folders) = ports("ports-execute").await;

    // `port-run` takes the result as a command block does.
    for (line, told) in [
        ("port-execute t:value", "ran 41"),
        ("port-execute t:quiet", "ran 0"),
        ("port-execute t:value function t:value", "ran 7"),
        ("function t:chained", "ran 41"),
        ("function t:unmet", "ran 0"),
    ] {
        says(&mut ann, &format!("port-run {line}"), &message(told)).await;
    }
    // Standard input is answered, after both steps.
    instance.command("port-execute t:value");
    let said = |lines: &[String]| lines.iter().any(|l| l.contains("count 1"));
    let deadline = clock::now() + PATIENCE;
    while !said(&logs::lines()) {
        assert!(clock::now() < deadline, "{:#?}", logs::lines());
        ticks_pass(&instance, 1).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_learns_why_a_test_would_not_start() {
    let (instance, mut ann, _folders) = ports("ports-test").await;

    for (test, told) in [
        ("acme:pass", "test false would start"),
        ("acme:none", "test false Test acme:none could not be found"),
    ] {
        says(&mut ann, &format!("port-test {test}"), &message(told)).await;
    }
    let told = message("test true A test environment function cannot run or stop tests");
    says(&mut ann, "test run acme:asks", &told).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_shows_a_hurt_tilt_and_a_totem_to_one_player_who_loses_nothing() {
    let (instance, mut ann, _folders) = ports("ports-pictures").await;
    let mut bob = joined(&instance, "Bob").await;
    scene::give(&instance, "Ann", "apple", 3);
    let apple = item("apple");
    told(&mut ann, |s| shows(s, apple)).await;
    ann.fought_for(Duration::from_secs(1)).await.unwrap();
    bob.fought_for(Duration::from_secs(1)).await.unwrap();

    // From the right: a quarter turn on from where the client counts.
    ann.command("port-tilt 90").await.unwrap();
    let got = fought_until(&mut ann, |got| !got.is_empty()).await;
    let [Fought::Flinched(me, yaw)] = got[..] else {
        panic!("{got:?}");
    };
    assert_eq!(yaw.to_bits(), 180.0_f32.to_bits());

    ann.command("port-totem minecraft:nether_star")
        .await
        .unwrap();
    let held = Fought::Slot {
        slot: 0,
        item: Some(apple),
    };
    let got = fought_until(&mut ann, |got| got.contains(&held)).await;
    let star = Fought::Slot {
        slot: 0,
        item: Some(item("nether_star")),
    };
    // No health and no damage: the three packets of the picture are all.
    assert_eq!(got, [star, Fought::Totem(me), held]);

    says(&mut ann, "port-totem acme:none", &message("no such item")).await;
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    none_in(&mut bob, 1000, read, |_: &Fought| true).await;
    instance.shutdown().await;
}

/// Whether the first hotbar slot of the client's own screen holds `item`.
fn shows(seen: &Seen, item: i32) -> bool {
    matches!(seen, Seen::Screen(s) if s.window == 0
        && s.at(36).is_some_and(|i| i.item == item))
}
