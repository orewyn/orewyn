//! `host:display`: a plugin shows a player a styled message, an action bar
//! and a title (milestone 0.0.11).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod common;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, seen};
use loam_testclient::Seen;

#[tokio::test]
async fn a_plugin_shows_a_styled_message_an_action_bar_and_a_title() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:display", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        assert_eq!(
            seen(&mut ann, 1000).await,
            [
                Seen::Message("[gold]*Hi* there".into()),
                Seen::ActionBar("3 online".into()),
                Seen::Title {
                    title: "[gold]Welcome".into(),
                    subtitle: "to the lobby".into(),
                    times: (5, 40, 5),
                },
            ],
            "at scope {scope:?}"
        );
        instance.shutdown().await;
    }
}
