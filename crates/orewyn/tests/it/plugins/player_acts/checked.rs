//! What a player types while the plugin that must check it fails (issue #3521): nobody gets
//! it, the player is told, and the plugin goes on. The plugin also fails for every line of the
//! console, which arranges these tests: the console needs no answer.

use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;

use super::creative_text::{named, put};
use super::items::write;
use super::{CHECKED, answered, first_line, only, start, start_plugins, told, type_on, world};
use crate::common::building::{HOTBAR, joined};
use crate::common::inventory::{Player, some};
use crate::common::plugins::Dir;
use crate::common::worlds::nothing_for;
use crate::common::{logs, scene};
use crate::signs::{GROUND, SIGN};

const UNCHECKED: &str = "Your text could not be checked, so it was not used. Try again soon";

/// Ann and Bob on an instance with the check and the scene plugin.
async fn checked() -> (Instance, Player, Player, Dir) {
    logs::capture();
    let dir = scene::add(only(CHECKED));
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let ann = Player::new(joined(&instance, "Ann").await);
    let bob = Player::new(joined(&instance, "Bob").await);
    (instance, ann, bob, dir)
}

/// Waits until Ann is told that her text was not checked.
async fn unchecked(ann: &mut Player) {
    let refused = |_: &Player, said: &[String]| said.iter().any(|s| s == UNCHECKED);
    let got = told(ann, refused).await;
    assert_eq!(got, [UNCHECKED]);
}

#[tokio::test]
async fn chat_that_was_not_checked_reaches_nobody_and_the_check_goes_on() {
    let (instance, mut ann, mut bob, _dir) = checked().await;
    // Far more traps than pause a plugin, and an answer that does not count.
    for text in ["crash 1", "crash 2", "crash 3", "crash 4", "long"] {
        ann.client.say(text).await.unwrap();
        unchecked(&mut ann).await;
    }
    // Bob reads nothing before the line that was checked, and no plugin heard of the others.
    ann.client.say("hello").await.unwrap();
    let hello = "<Ann> hello".to_owned();
    let all = |_: &Player, said: &[String]| said.len() >= 2;
    let mut to_ann = told(&mut ann, all).await;
    to_ann.sort();
    assert_eq!(to_ann, [hello.as_str(), "heard hello"]);
    let to_bob = told(&mut bob, |_, said| !said.is_empty()).await;
    assert_eq!(to_bob, [hello]);
    ann.client.say("bad").await.unwrap();
    nothing_for(&mut bob.client, 800, |s| matches!(s, Seen::Message(_))).await;

    let stats = instance.kernel_stats();
    assert!(stats.pauses().is_empty(), "{:?}", stats.pauses());
    let critical = (CHECKED.to_owned(), "makes a required check".to_owned());
    assert_eq!(stats.critical_plugins(), [critical]);
    let alerts = logs::lines();
    let alerts = alerts.iter().filter(|l| l.contains("a required check"));
    assert_eq!(alerts.count(), 1, "one alert for all of them");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_command_that_was_not_checked_does_not_run() {
    let (instance, mut ann, _bob, _dir) = checked().await;
    ann.client.command("echo crash").await.unwrap();
    unchecked(&mut ann).await;
    ann.client.command("echo hello").await.unwrap();
    let got = told(&mut ann, |_, said| !said.is_empty()).await;
    assert_eq!(got, ["echo hello"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_command_without_free_text_runs_while_the_check_fails() {
    let (instance, mut ann, mut bob, _dir) = checked().await;
    ann.client.command("version").await.unwrap();
    let versions = |_: &Player, said: &[String]| said.len() >= 3;
    let got = told(&mut ann, versions).await;
    assert!(got[0].starts_with("Minecraft version: "), "{got:?}");
    ann.client.command("whisper Bob crash").await.unwrap();
    unchecked(&mut ann).await;
    nothing_for(&mut bob.client, 800, |s| matches!(s, Seen::Message(_))).await;
    // A line that names no command is refused too: nobody knows what it holds.
    ann.client.command("crash").await.unwrap();
    unchecked(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sign_and_a_book_that_were_not_checked_stay_as_they_were() {
    let (instance, mut ann, mut bob, _dir) = checked().await;
    scene::give(&instance, "Ann", "oak_sign", 1);
    ann.until(|p| p.own.at(36) == some("oak_sign", 1)).await;
    ann.use_on(GROUND).await;
    ann.until(|p| !p.editors.is_empty()).await;
    type_on(&mut ann, SIGN, true, "crash").await;
    unchecked(&mut ann).await;
    let empty = |p: &Player| first_line(p).unwrap_or_default().is_empty();
    bob.stays(600, empty).await;

    scene::give(&instance, "Ann", "writable_book", 1);
    ann.until(|p| p.own.at(36) == some("writable_book", 1))
        .await;
    write(&mut ann, Some("crash")).await;
    unchecked(&mut ann).await;
    ann.until(|p| p.own.size > 0).await;
    assert_eq!(ann.own.at(36), some("writable_book", 1));
    write(&mut ann, Some("Mine")).await;
    ann.until(|p| p.own.size > 0 && p.own.at(36) == some("written_book", 1))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_item_that_was_not_checked_is_not_taken() {
    let (instance, dir) = start(CHECKED, "creative", None).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    answered(&mut ann).await;
    // Far more traps than pause a plugin.
    for _ in 0..5 {
        put(&mut ann, HOTBAR, "stick", named("crash")).await;
        unchecked(&mut ann).await;
        ann.until(|p| p.own.size > 0).await;
        assert_eq!(ann.own.at(36), None);
    }
    put(&mut ann, HOTBAR, "stick", named("fine")).await;
    put(&mut ann, HOTBAR + 1, "stick", named("bad")).await;
    ann.until(|p| p.own.size > 0).await;
    assert_eq!(ann.own.at(36), some("stick", 1));
    assert_eq!(ann.own.at(37), None);
    assert!(instance.kernel_stats().pauses().is_empty());
    instance.shutdown().await;
    drop(dir);
}

#[tokio::test]
async fn the_start_stops_when_a_required_check_lacks_an_approval() {
    let dir = only(CHECKED).withhold(CHECKED, "host:display/write");
    let started = crate::common::plugins::try_start(&dir, "", Vec::new()).await;
    let error = format!("{:#}", started.err().expect("the start is refused"));
    let why = "a required check needs test:acts-checked, which does not load";
    assert!(error.contains(why), "{error}");
}
