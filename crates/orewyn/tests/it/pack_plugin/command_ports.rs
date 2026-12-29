//! The calls that a plugin needs to provide `/title`, `/recipe`, `/dialog`, `/test`,
//! `/function` and `/return`.

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use super::{put, started_with};
use crate::block_based_tests::{pack, wired};
use crate::common::folders::pack_meta;
use crate::common::worlds::{message, seen};

async fn says(client: &mut TestClient, line: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    seen(client, 600).await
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
        ("stop", "return 3\nsay after"),
        ("chain", "return run say last\nsay after"),
        ("outer", "function t:value\nsay next"),
        ("asks", "port-test acme:none"),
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
        let heard = says(&mut ann, &format!("port-run {line}")).await;
        assert!(heard.contains(&message(told)), "{line}: {heard:?}");
    }
    for (name, said, unsaid) in [("stop", None, "after"), ("chain", Some("last"), "after")] {
        let heard = says(&mut ann, &format!("function t:{name}")).await;
        let chat = |text: &str| message(&format!("[Ann] {text}"));
        assert!(!heard.contains(&chat(unsaid)), "{name}: {heard:?}");
        if let Some(said) = said {
            assert!(heard.contains(&chat(said)), "{name}: {heard:?}");
        }
    }
    // A `return` in a function that another calls ends the called one alone.
    let heard = says(&mut ann, "function t:outer").await;
    assert!(heard.contains(&message("[Ann] next")), "{heard:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sends_title_parts_counts_recipes_and_closes_dialogs() {
    let (instance, mut ann, _folders) = ports("ports-screens").await;

    let heard = says(&mut ann, "port-title parts").await;
    let title = Seen::Title {
        title: "Big".to_owned(),
        subtitle: "below".to_owned(),
        times: (20, 40, 5),
    };
    assert!(heard.contains(&title), "{heard:?}");
    let heard = says(&mut ann, "port-title hide").await;
    assert!(heard.contains(&Seen::TitlesCleared(false)), "{heard:?}");
    let heard = says(&mut ann, "port-title reset").await;
    assert!(heard.contains(&Seen::TitlesCleared(true)), "{heard:?}");

    for (line, told) in [
        ("give minecraft:chest", "give 1"),
        ("give minecraft:chest", "give 0"),
        ("take minecraft:chest", "take 1"),
        ("take minecraft:chest", "take 0"),
    ] {
        let heard = says(&mut ann, &format!("port-recipe {line}")).await;
        assert!(heard.contains(&message(told)), "{line}: {heard:?}");
    }

    says(&mut ann, "dialog show Ann minecraft:server_links").await;
    let heard = says(&mut ann, "port-dialog").await;
    assert!(heard.contains(&Seen::DialogCleared), "{heard:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_learns_why_a_test_would_not_start() {
    let (instance, mut ann, _folders) = ports("ports-test").await;

    for (test, told) in [
        ("acme:pass", "test false would start"),
        ("acme:none", "test false Test acme:none could not be found"),
    ] {
        let heard = says(&mut ann, &format!("port-test {test}")).await;
        assert!(heard.contains(&message(told)), "{test}: {heard:?}");
    }
    let heard = says(&mut ann, "test run acme:asks").await;
    let told = message("test true A test environment function cannot run or stop tests");
    assert!(heard.contains(&told), "{heard:?}");
    instance.shutdown().await;
}
