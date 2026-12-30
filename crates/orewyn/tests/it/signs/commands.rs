//! The commands that a click on a sign runs.

use std::time::Instant;

use orewyn::instance::Instance;

use super::{GROUND, SIGN, give, type_on};
use crate::common::building::{item, state_of};
use crate::common::movement::PATIENCE;
use crate::common::setups::caught_up;
use crate::displays::books::setup;

/// A sign at `SIGN` whose first two front lines run these commands, beside `extra` data.
fn command_sign(instance: &Instance, extra: &str, [first, second]: [&str; 2]) {
    let line = |text: &str, command: &str| {
        format!(r#"{{text:"{text}",click_event:{{action:"run_command",command:"{command}"}}}}"#)
    };
    let (first, second) = (line("go", first), line("on", second));
    let [x, y, z] = SIGN;
    instance.command(&format!(
        r#"setblock {x} {y} {z} oak_sign[rotation=8]{{{extra}front_text:{{messages:[{first},{second},{{text:""}},{{text:""}}]}}}}"#
    ));
}

#[tokio::test]
async fn a_click_runs_the_commands_of_a_sign_from_its_block_as_an_operator_in_silence() {
    let (instance, mut ann) = setup(None).await;
    // Above the sign, from its middle; then what only an operator may, on who clicked.
    command_sign(
        &instance,
        "allow_op_features:1b,",
        ["setblock ~ ~2 ~ stone", "/give @s diamond"],
    );
    let [x, y, z] = SIGN;
    let sign = state_of("oak_sign[rotation=8]");
    ann.until(|ann| ann.client.block_at(x, y, z) == sign).await;

    ann.use_on(SIGN).await;
    let diamond = item("diamond");
    let stone = state_of("stone");
    let mut said = Vec::new();
    let deadline = Instant::now() + PATIENCE;
    while (ann.client.block_at(x, y + 2, z) != stone
        || ann.own.slots.iter().all(|(_, s)| s.item != diamond))
        && Instant::now() < deadline
    {
        said.extend(ann.wait(100).await);
    }
    said.extend(caught_up(&instance, &mut ann, "Ann").await);
    assert_eq!(ann.client.block_at(x, y + 2, z), stone);
    assert!(ann.own.slots.iter().any(|(_, s)| s.item == diamond));
    assert_eq!(said, Vec::<String>::new());
    ann.stays(300, |ann| ann.editors.is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sign_that_may_not_run_commands_says_so_and_typed_text_runs_nothing() {
    let (instance, mut ann) = setup(None).await;
    command_sign(&instance, "", ["setblock ~ ~2 ~ stone", "give @s diamond"]);
    let [x, y, z] = SIGN;
    let sign = state_of("oak_sign[rotation=8]");
    ann.until(|ann| ann.client.block_at(x, y, z) == sign).await;
    ann.use_on(SIGN).await;
    ann.until(|ann| !ann.bar.is_empty()).await;
    assert!(
        ann.bar[0].contains("click_actions_disabled"),
        "{:?}",
        ann.bar
    );
    let air = state_of("air");
    ann.stays(300, |ann| {
        ann.editors.is_empty() && ann.client.block_at(x, y + 2, z) == air
    })
    .await;

    // What a player types is only text, so a click opens the editor again.
    instance.command(&format!("setblock {x} {y} {z} air"));
    give(&instance, &mut ann, "oak_sign").await;
    ann.use_on(GROUND).await;
    ann.until(|ann| ann.editors.len() == 1).await;
    type_on(&mut ann, SIGN, true, "/give @s diamond").await;
    give(&instance, &mut ann, "stick").await;
    ann.use_on(SIGN).await;
    ann.until(|ann| ann.editors.len() == 2).await;
    let diamond = item("diamond");
    ann.stays(300, |ann| {
        ann.own.slots.iter().all(|(_, s)| s.item != diamond)
    })
    .await;
    instance.shutdown().await;
}
