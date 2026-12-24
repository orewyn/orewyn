//! The parts of a text of a plugin reach the client: clicks, hovers,
//! translations, key bindings, insertions, fonts and shadow colours.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, seen};
use orewyn::tools::testclient::Seen;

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
