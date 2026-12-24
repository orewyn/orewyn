//! The tab list of `host:display`: header and footer, names, order and who is
//! listed, for everyone or for one viewer (ADR i0515).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join};
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Other, TestClient};

async fn seen(client: &mut TestClient) -> Vec<Other> {
    client.others_for(Duration::from_millis(600)).await.unwrap()
}

fn headers(seen: &[Other]) -> Vec<(&str, &str)> {
    seen.iter()
        .filter_map(|o| match o {
            Other::Header { header, footer } => Some((header.as_str(), footer.as_str())),
            _ => None,
        })
        .collect()
}

/// The name, order and list flag that the last change of `who` gave.
fn entry(
    seen: &[Other],
    who: orewyn::tools::testclient::protocol::Uuid,
) -> Option<(Option<String>, i32, bool)> {
    seen.iter().rev().find_map(|o| match o {
        Other::Listed {
            uuid,
            display,
            order,
            listed,
            ..
        } if *uuid == who => Some((
            display.clone().flatten(),
            order.unwrap_or(0),
            listed.unwrap_or(true),
        )),
        _ => None,
    })
}

#[tokio::test]
async fn a_plugin_changes_the_tab_list_until_it_is_turned_off() {
    for scope in SCOPES {
        let dir = only("test:tablist", scope);
        let instance = plugins::start(&dir, TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut bob, _) = join(&instance, "Bob").await;
        let (a, b) = (offline_uuid("Ann"), offline_uuid("Bob"));
        seen(&mut ann).await;
        seen(&mut bob).await;

        ann.command("tab header Welcome").await.unwrap();
        assert_eq!(
            headers(&seen(&mut ann).await),
            [("Welcome", "below")],
            "{scope}"
        );
        assert_eq!(
            headers(&seen(&mut bob).await),
            [("Welcome", "below")],
            "{scope}"
        );
        ann.command("tab mine Yours").await.unwrap();
        assert_eq!(headers(&seen(&mut ann).await), [("Yours", "")], "{scope}");
        assert_eq!(headers(&seen(&mut bob).await), [], "{scope}");
        let (mut carl, _) = join(&instance, "Carl").await;
        assert_eq!(
            headers(&seen(&mut carl).await),
            [("Welcome", "below")],
            "{scope}"
        );
        seen(&mut ann).await;
        seen(&mut bob).await;

        ann.command("tab set Ann Boss 5").await.unwrap();
        ann.command("tab set Bob Second 9").await.unwrap();
        for client in [&mut ann, &mut bob, &mut carl] {
            let got = seen(client).await;
            let gold = |name: &str| Some(format!("[gold]{name}"));
            assert_eq!(
                entry(&got, a),
                Some((gold("Boss"), 5, true)),
                "{scope}: {got:?}"
            );
            assert_eq!(
                entry(&got, b),
                Some((gold("Second"), 9, true)),
                "{scope}: {got:?}"
            );
        }

        ann.command("tab hide Bob").await.unwrap();
        let got = seen(&mut ann).await;
        assert_eq!(entry(&got, b).map(|e| e.2), Some(false), "{scope}: {got:?}");
        assert_eq!(entry(&seen(&mut carl).await, b), None, "{scope}");

        // Without its package, the next reload removes the plugin.
        std::fs::remove_dir_all(&dir.path).unwrap();
        let got = ann.others_for(Duration::from_secs(4)).await.unwrap();
        assert_eq!(headers(&got), [("", "")], "{scope}: {got:?}");
        assert_eq!(entry(&got, a), Some((None, 0, true)), "{scope}: {got:?}");
        assert_eq!(entry(&got, b), Some((None, 0, true)), "{scope}: {got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_change_asked_in_the_call_that_disables_the_plugin_does_not_stay() {
    let limit = format!("{TWO_WORLDS}\n[plugin-limits]\ntraps-before-disable = 1\n");
    let instance = plugins::start(&only("test:tablist", ""), &limit).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann).await;
    ann.command("tab boom").await.unwrap();
    let got = seen(&mut ann).await;
    assert_eq!(headers(&got), [], "{got:?}");
    instance.shutdown().await;
}
