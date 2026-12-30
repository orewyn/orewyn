//! The tab list of `host:display`: header and footer, names, order and who is
//! listed, for everyone or for one viewer (ADR-0362).

use crate::common;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, no_others_for, others_until};
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Other, TestClient};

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

fn headed(o: &Other) -> bool {
    matches!(o, Other::Header { .. })
}

/// Waits for a header, which must be `want`, and then a while: no other may come.
async fn hears_header(client: &mut TestClient, want: (&str, &str)) {
    let got = others_until(client, |got| got.iter().any(headed)).await;
    assert_eq!(headers(&got), [want]);
    no_others_for(client, 600, headed).await;
}

#[tokio::test]
async fn a_plugin_changes_the_tab_list_until_it_is_turned_off() {
    let dir = only("test:tablist");
    // A client is not read while the test waits for another one.
    let worlds = TWO_WORLDS.replace("timeout-ms = 4000", "timeout-ms = 60000");
    let instance = plugins::start(&dir, &worlds).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let (a, b) = (offline_uuid("Ann"), offline_uuid("Bob"));

    ann.command("tab header Welcome").await.unwrap();
    hears_header(&mut ann, ("Welcome", "below")).await;
    hears_header(&mut bob, ("Welcome", "below")).await;
    ann.command("tab mine Yours").await.unwrap();
    hears_header(&mut ann, ("Yours", "")).await;
    no_others_for(&mut bob, 600, headed).await;
    let (mut carl, _) = join(&instance, "Carl").await;
    hears_header(&mut carl, ("Welcome", "below")).await;

    ann.command("tab set Ann Boss 5").await.unwrap();
    ann.command("tab set Bob Second 9").await.unwrap();
    let gold = |name: &str| Some(format!("[gold]{name}"));
    let (boss, second) = (
        Some((gold("Boss"), 5, true)),
        Some((gold("Second"), 9, true)),
    );
    for client in [&mut ann, &mut bob, &mut carl] {
        let named = |got: &[Other]| entry(got, a) == boss && entry(got, b) == second;
        let got = others_until(client, named).await;
        assert!(named(&got), "{got:?}");
    }

    ann.command("tab hide Bob").await.unwrap();
    let unlisted = |got: &[Other]| entry(got, b).map(|e| e.2) == Some(false);
    let got = others_until(&mut ann, unlisted).await;
    assert!(unlisted(&got), "{got:?}");
    let of_bob = |o: &Other| matches!(o, Other::Listed { uuid, .. } if *uuid == b);
    no_others_for(&mut carl, 600, of_bob).await;

    // Without its package, the next reload removes the plugin.
    std::fs::remove_dir_all(&dir.path).unwrap();
    let reset = Some((None, 0, true));
    let removed =
        |got: &[Other]| got.iter().any(headed) && entry(got, a) == reset && entry(got, b) == reset;
    let got = others_until(&mut ann, removed).await;
    assert_eq!(headers(&got), [("", "")], "{got:?}");
    assert!(removed(&got), "{got:?}");
    instance.shutdown().await;
}
