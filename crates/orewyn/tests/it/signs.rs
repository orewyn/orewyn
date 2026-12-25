//! Signs by hand: the editor of a placed sign, what others are shown, dyes, ink sacs and
//! honeycomb, and what survives a restart.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::protocol::{Nbt, Position, VarInt};
use orewyn::tools::testclient::protocol::generated::play::serverbound::SignUpdate;

use crate::common::building::{joined, start, state_of, world};
use crate::common::inventory::Player;

/// The stone that the sign is placed on, and the sign.
const GROUND: [i32; 3] = [1, 62, 1];
const SIGN: [i32; 3] = [1, 63, 1];

async fn setup(storage: Option<&std::path::Path>) -> (Instance, Player) {
    let instance = start(&world("survival", 0.5, storage), "stone").await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (instance, ann)
}

async fn give(instance: &Instance, ann: &mut Player, item: &str) {
    instance.command("clear Ann");
    instance.command(&format!("give Ann {item}"));
    ann.wait(500).await;
}

async fn type_on(player: &mut Player, at: [i32; 3], front: bool, first: &str) {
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
    let [x, y, z] = SIGN;
    let (_, data) = player.client.block_entity_at(x, y, z)?;
    let Some(Nbt::Compound(data)) = data else {
        return None;
    };
    if key == "is_waxed" {
        return data.get(key).cloned();
    }
    let Some(Nbt::Compound(front)) = data.get("front_text") else {
        return None;
    };
    front.get(key).cloned()
}

fn first_line(player: &Player) -> Option<String> {
    let Some(Nbt::List(lines)) = tag(player, "messages") else {
        return None;
    };
    lines.items().first()?.as_str().map(str::to_owned)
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
