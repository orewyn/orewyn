//! What a click on a sign asks of plugins and of the client: plugin commands, dialogs and
//! `custom` click events.

use crate::common::clock::count_ticks;
use orewyn::instance::Instance;
use orewyn::protocol::{Identifier, LengthPrefixed, OptionalNbt};
use orewyn::tools::testclient::protocol::generated::play::serverbound::CustomClickAction;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{joined, providers, world};
use crate::common::clients::only;
use crate::common::lists::answer;
use crate::common::movement::PATIENCE;
use crate::common::plugins;
use crate::common::scene;
use crate::common::worlds::{message, messages_until, nothing_for, until};

const SIGN: [i32; 3] = [1, 63, 1];

/// A sign with a click event on each front line, which may act if `allowed`.
fn sign(instance: &Instance, allowed: bool) {
    let lines = [
        r#"action:"run_command",command:"poke ~ ~ ~""#,
        r#"action:"custom",id:"acme:shop",payload:{price:3}"#,
        r#"action:"show_dialog",dialog:{type:"minecraft:notice",title:"Welcome"}"#,
        r#"action:"show_dialog",dialog:"minecraft:server_links""#,
    ]
    .map(|e| format!(r#"{{text:"x",click_event:{{{e}}}}}"#))
    .join(",");
    let allowed = u8::from(allowed);
    let sign =
        format!("oak_sign{{allow_op_features:{allowed}b,front_text:{{messages:[{lines}]}}}}");
    scene::block(instance, SIGN, &sign);
}

/// Waits until the console has run what it was told before, and reads what Bob was told.
async fn ran(instance: &Instance, bob: &mut TestClient) {
    scene::tell(instance, "Bob", "caught up");
    let said = messages_until(bob, "caught up", PATIENCE).await;
    assert_eq!(said.last().map(String::as_str), Some("caught up"));
}

/// Whether a click brought `event`.
fn brought(event: &Seen) -> bool {
    matches!(
        event,
        Seen::Message(_) | Seen::Dialog(_) | Seen::RegistryDialog(_)
    )
}

/// The chat messages, sorted, and the dialogs, in their order, that a click brought: it waits
/// until the click is handled and `replies` of them came, and then for no more.
async fn click(
    client: &mut TestClient,
    sequence: i32,
    replies: usize,
) -> (Vec<String>, Vec<String>) {
    client
        .use_item_on_at(SIGN, BlockFace::Up, 1.0, sequence)
        .await
        .unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let done = |got: &[Seen]| {
        let handled = |s: &Seen| matches!(s, Seen::BlockAck(n) if *n >= sequence);
        got.iter().any(handled) && got.iter().filter(|s| brought(s)).count() >= replies
    };
    let got = until(client, read, done).await;
    assert!(done(&got), "{got:?}");
    nothing_for(client, 800, brought).await;
    let (mut said, mut dialogs) = (Vec::new(), Vec::new());
    for event in got {
        match event {
            Seen::Message(m) => said.push(m),
            Seen::Dialog(d) => dialogs.push(d.title),
            Seen::RegistryDialog(_) => dialogs.push("registry".to_owned()),
            _ => {}
        }
    }
    said.sort_unstable();
    (said, dialogs)
}

#[tokio::test]
async fn a_click_on_a_sign_reaches_plugins_and_shows_its_dialogs() {
    let dir = scene::add(only("test:commands"));
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut bob = joined(&instance, "Bob").await;
    sign(&instance, true);
    ran(&instance, &mut bob).await;

    // Bob may not type it: the sign runs it as an operator of level 2.
    let typed = answer(&mut bob, "poke ~ ~ ~").await;
    assert!(typed.contains("Unknown"), "{typed}");
    ran(&instance, &mut bob).await;

    let (said, dialogs) = click(&mut bob, 1, 4).await;
    // What the command returns is not among them: a sign's command is answered by nothing.
    assert_eq!(
        said,
        [
            "custom acme:shop Some(\"{price:3}\") Some([1, 63, 1])",
            "poke Some([1, 63, 1]) at [1.5, 63.5, 1.5]",
        ]
    );
    assert_eq!(dialogs, ["Welcome", "registry"]);

    // A click that the client makes itself, as of a dialog of a data pack.
    let own = CustomClickAction {
        id: Identifier::new("acme:own").unwrap(),
        payload: LengthPrefixed(OptionalNbt(None)),
    };
    bob.send_packet(&own).await.unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let want = message("custom acme:own None None");
    let got = until(&mut bob, read, |got| got.contains(&want)).await;
    assert!(got.contains(&want), "{got:#?}");

    // A sign that may not act does none of it.
    sign(&instance, false);
    ran(&instance, &mut bob).await;
    let (said, dialogs) = click(&mut bob, 2, 0).await;
    assert_eq!((said, dialogs), (Vec::new(), Vec::new()));
    instance.shutdown().await;
}
