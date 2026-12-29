//! Signs by hand: the editor of a placed sign, what others are shown, dyes, ink sacs and
//! honeycomb, and what survives a restart.

use orewyn::instance::Instance;
use orewyn::protocol::{Nbt, Position, VarInt};
use orewyn::tools::testclient::protocol::generated::play::serverbound::SignUpdate;

use crate::common::building::{item, joined, state_of};
use crate::common::inventory::Player;
use crate::displays::books::setup;

/// The stone that the sign is placed on, and the sign.
pub(crate) const GROUND: [i32; 3] = [1, 62, 1];
pub(crate) const SIGN: [i32; 3] = [1, 63, 1];

async fn give(instance: &Instance, ann: &mut Player, item: &str) {
    instance.command("clear Ann");
    instance.command(&format!("give Ann {item}"));
    ann.wait(500).await;
}

pub(crate) async fn type_on(player: &mut Player, at: [i32; 3], front: bool, first: &str) {
    let [x, y, z] = at;
    let lines = [first, "two", "", ""].map(|l| l.to_owned().try_into().unwrap());
    let update = SignUpdate {
        pos: Position::new(x, y, z).unwrap(),
        lines,
        slot: VarInt(i32::from(front)),
    };
    player.client.send_packet(&update).await.unwrap();
}

/// What the client's sign says under `key` of its front text, or of the sign with no face.
fn tag(player: &Player, key: &str) -> Option<Nbt> {
    let face = (key != "is_waxed").then_some("front_text");
    under(player, face, key)
}

fn under(player: &Player, face: Option<&str>, key: &str) -> Option<Nbt> {
    let [x, y, z] = SIGN;
    let (_, data) = player.client.block_entity_at(x, y, z)?;
    let Some(Nbt::Compound(data)) = data else {
        return None;
    };
    let Some(face) = face else {
        return data.get(key).cloned();
    };
    let Some(Nbt::Compound(face)) = data.get(face) else {
        return None;
    };
    face.get(key).cloned()
}

fn line_of(player: &Player, face: &str) -> Option<String> {
    let Some(Nbt::List(lines)) = under(player, Some(face), "messages") else {
        return None;
    };
    lines.items().first()?.as_str().map(str::to_owned)
}

pub(crate) fn first_line(player: &Player) -> Option<String> {
    line_of(player, "front_text")
}

#[tokio::test]
async fn a_placed_sign_opens_its_editor_and_others_see_what_is_typed() {
    let (instance, mut ann) = setup(None).await;
    let mut bob = Player::new(joined(&instance, "Bob").await);
    give(&instance, &mut ann, "oak_sign").await;

    ann.use_on(GROUND).await;
    ann.until(|ann| !ann.editors.is_empty()).await;
    assert_eq!(ann.editors, [(SIGN, true)]);
    let [x, y, z] = SIGN;
    assert_eq!(
        ann.client.block_at(x, y, z),
        state_of("oak_sign[rotation=8]")
    );

    type_on(&mut ann, SIGN, true, "§cHello").await;
    bob.until(|bob| first_line(bob).as_deref() == Some("Hello"))
        .await;

    // The editor shut with that: more of it changes nothing.
    type_on(&mut ann, SIGN, true, "again").await;
    ann.wait(600).await;
    bob.wait(100).await;
    assert_eq!(first_line(&bob).as_deref(), Some("Hello"));

    // A click opens it again, but not for two players at once.
    give(&instance, &mut ann, "stick").await;
    ann.use_on(SIGN).await;
    ann.until(|ann| ann.editors.len() == 2).await;
    bob.use_on(SIGN).await;
    assert!(bob.editors.is_empty());
    type_on(&mut bob, SIGN, true, "Bob").await;
    type_on(&mut ann, SIGN, true, "Ann").await;
    bob.until(|bob| first_line(bob).as_deref() == Some("Ann"))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn dyes_ink_sacs_and_honeycomb_change_a_sign_which_is_kept_over_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let storage = folder.path().join("world");
    let (instance, mut ann) = setup(Some(&storage)).await;
    give(&instance, &mut ann, "oak_sign").await;
    ann.use_on(GROUND).await;
    ann.until(|ann| !ann.editors.is_empty()).await;

    // A dye does nothing on a blank face, which opens instead.
    give(&instance, &mut ann, "red_dye").await;
    type_on(&mut ann, SIGN, true, "").await;
    ann.wait(300).await;
    type_on(&mut ann, SIGN, true, "Shop").await;
    give(&instance, &mut ann, "stick").await;
    ann.use_on(SIGN).await;
    type_on(&mut ann, SIGN, true, "Shop").await;
    ann.until(|ann| first_line(ann).as_deref() == Some("Shop"))
        .await;

    give(&instance, &mut ann, "red_dye").await;
    ann.use_on(SIGN).await;
    ann.until(|ann| tag(ann, "color") == Some(Nbt::String("red".into())))
        .await;
    give(&instance, &mut ann, "glow_ink_sac").await;
    ann.use_on(SIGN).await;
    ann.until(|ann| tag(ann, "has_glowing_text") == Some(Nbt::Byte(1)))
        .await;
    give(&instance, &mut ann, "ink_sac").await;
    ann.use_on(SIGN).await;
    ann.until(|ann| tag(ann, "has_glowing_text") == Some(Nbt::Byte(0)))
        .await;
    give(&instance, &mut ann, "honeycomb").await;
    ann.use_on(SIGN).await;
    ann.until(|ann| tag(ann, "is_waxed") == Some(Nbt::Byte(1)))
        .await;

    // Waxed: no editor, and a dye changes nothing.
    let editors = ann.editors.len();
    give(&instance, &mut ann, "blue_dye").await;
    ann.use_on(SIGN).await;
    assert_eq!(ann.editors.len(), editors);
    assert_eq!(tag(&ann, "color"), Some(Nbt::String("red".into())));
    drop(ann);
    instance.shutdown().await;

    let (instance, mut ann) = setup(Some(&storage)).await;
    ann.until(|ann| first_line(ann).as_deref() == Some("Shop"))
        .await;
    assert_eq!(tag(&ann, "color"), Some(Nbt::String("red".into())));
    assert_eq!(tag(&ann, "is_waxed"), Some(Nbt::Byte(1)));
    instance.shutdown().await;
}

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
    let mut said = Vec::new();
    ann.until(|ann| ann.client.block_at(x, y + 2, z) == state_of("stone"))
        .await;
    said.extend(ann.wait(600).await);
    let diamond = item("diamond");
    assert!(ann.own.slots.iter().any(|(_, s)| s.item == diamond));
    assert_eq!(said, Vec::<String>::new());
    assert!(ann.editors.is_empty());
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
    assert!(ann.editors.is_empty());
    assert_eq!(ann.client.block_at(x, y + 2, z), state_of("air"));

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
    assert!(ann.own.slots.iter().all(|(_, s)| s.item != diamond));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sign_item_with_text_places_a_sign_that_shows_it() {
    let (instance, mut ann) = setup(None).await;
    let side = |text: &str| format!(r#"{{messages:["{text}","","",""]}}"#);
    let (front, back) = (side("front"), side("back"));
    let text = format!("sign_text_front={front},sign_text_back={back},waxed={{}}");
    give(&instance, &mut ann, &format!("oak_sign[{text}]")).await;
    ann.use_on(GROUND).await;
    ann.until(|ann| first_line(ann).as_deref() == Some("front"))
        .await;
    assert_eq!(line_of(&ann, "back_text").as_deref(), Some("back"));
    assert_eq!(tag(&ann, "is_waxed"), Some(Nbt::Byte(1)));
    assert!(ann.editors.is_empty());
    instance.shutdown().await;
}
