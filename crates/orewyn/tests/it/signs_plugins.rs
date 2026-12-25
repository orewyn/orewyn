//! What a click on a sign asks of plugins and of the client: plugin commands, dialogs and
//! `custom` click events.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::protocol::{Identifier, LengthPrefixed, OptionalNbt};
use orewyn::tools::testclient::protocol::generated::play::serverbound::CustomClickAction;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{joined, providers, world};
use crate::common::clients::only;
use crate::common::lists::run;
use crate::common::plugins;
use crate::common::worlds::{message, seen};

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
    let [x, y, z] = SIGN;
    let allowed = u8::from(allowed);
    instance.command(&format!(
        "setblock {x} {y} {z} oak_sign{{allow_op_features:{allowed}b,front_text:{{messages:[{lines}]}}}}"
    ));
}

/// The chat messages, sorted, and the dialogs, in their order, that a click brought.
async fn click(client: &mut TestClient, sequence: i32) -> (Vec<String>, Vec<String>) {
    client
        .use_item_on_at(SIGN, BlockFace::Up, 1.0, sequence)
        .await
        .unwrap();
    let (mut said, mut dialogs) = (Vec::new(), Vec::new());
    for event in seen(client, 1500).await {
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
    let dir = only("test:commands", "");
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let mut bob = joined(&instance, "Bob").await;
    seen(&mut bob, 400).await;
    sign(&instance, true);
    seen(&mut bob, 800).await;

    // Bob may not type it: the sign runs it as an operator of level 2.
    let typed = format!("{:?}", run(&mut bob, "poke ~ ~ ~").await);
    assert!(typed.contains("Unknown"), "{typed}");

    let (said, dialogs) = click(&mut bob, 1).await;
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
    let got = seen(&mut bob, 800).await;
    assert!(
        got.contains(&message("custom acme:own None None")),
        "{got:#?}"
    );

    // A sign that may not act does none of it.
    sign(&instance, false);
    seen(&mut bob, 800).await;
    let (said, dialogs) = click(&mut bob, 2).await;
    assert_eq!((said, dialogs), (Vec::new(), Vec::new()));
    instance.shutdown().await;
}
