//! The parts of a text of a plugin reach the client: clicks, hovers,
//! translations, key bindings, insertions, fonts and shadow colours.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, seen};
use orewyn::tools::testclient::{LoginOutcome, Seen, TestClient};

#[tokio::test]
async fn every_part_of_a_text_reaches_the_client() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:richtext", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let found = seen(&mut ann, 1500).await;
        let message = "<run_command /spawn><show_text Go home>run<suggest_command /msg >ask\
            <open_url https://example.org>web<copy_to_clipboard seed>copy\
            <show_item 3 minecraft:diamond>gem<insertion Ann><font minecraft:uniform>Ann\
            <shadow #ff112233>dimdeath.attack.lava(Ann){key.jump}";
        let expected = [
            Seen::Message(message.into()),
            Seen::Title {
                title: "<run_command /a>Hello".into(),
                subtitle: "{key.sneak}".into(),
                times: (5, 40, 5),
            },
        ];
        for one in &expected {
            assert!(found.contains(one), "at scope {scope:?}: {found:#?}");
        }
        let menu = format!("{found:?}");
        assert!(menu.contains("container.enderchest"), "{menu}");
        assert!(menu.contains("<show_text <font alt>Open>Map"), "{menu}");
        assert!(menu.contains("is not an http or https address"), "{menu}");
        assert!(
            menu.contains("there is no item `minecraft:no_such_item`"),
            "{menu}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn the_texts_of_events_keep_their_parts() {
    let instance = plugins::start(&only("test:richevents", ""), TWO_WORLDS).await;
    let mut pinger = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = pinger.status().await.unwrap();
    let motd = status["description"].to_string();
    assert!(
        motd.contains("show_text") && motd.contains("Welcome"),
        "{motd}"
    );

    let mut eve = TestClient::connect(instance.local_addr()).await.unwrap();
    let LoginOutcome::Disconnected(why) = eve.login("Eve", |_, _| {}).await.unwrap() else {
        panic!("Eve was let in");
    };
    let why = why.to_string();
    assert!(
        why.contains("open_url") && why.contains("https://example.org"),
        "{why}"
    );

    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 500).await;
    ann.say("hi").await.unwrap();
    let found = seen(&mut ann, 1500).await;
    let format = "<run_command /msg><show_text <show_item 1 minecraft:diamond>Ann>";
    let said = Seen::Message(format!("{format}[Ann]hi"));
    let read = Seen::Message(format!("{format}[{{name}}]{{message}}"));
    assert!(found.contains(&said), "{found:#?}");
    assert!(found.contains(&read), "{found:#?}");

    ann.say("unknown").await.unwrap();
    let found = seen(&mut ann, 1500).await;
    let plain = Seen::Message("<Ann> unknown".into());
    assert!(found.contains(&plain), "{found:#?}");
    instance.shutdown().await;
}
