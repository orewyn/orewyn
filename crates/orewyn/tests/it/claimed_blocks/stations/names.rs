//! The name that a player types at an anvil, with a plugin that checks it
//! ([ADR-3522](../../../../../../docs/adr/ADR-3522-plugins-check-the-names-typed-at-anvils.md)):
//! what the player is offered, and what another client sees of the item.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::play::serverbound::RenameItem;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{Dir, open, put, start_in, stations_and};
use crate::common::building::joined;
use crate::common::clock;
use crate::common::inventory::{Player, some};
use crate::common::movement::PATIENCE;
use crate::containers::enchanting::set_experience;

const UNCHECKED: &str = "Your text could not be checked, so it was not used. Try again soon";

/// Ann at a claimed anvil with a stick and diamonds, and Bob beside her. Only the check
/// `test:acts-<check>` hears the names, as `decides` says in its manifest.
async fn at_an_anvil(
    check: &str,
    decides: &str,
) -> (Dir, tempfile::TempDir, Instance, Player, TestClient) {
    let manifest = format!(
        "id = \"test:acts-{check}\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:display/write\", \"host:players/change\"]\n\
         [events.\"orewyn:player/rename-item\"]\n{decides}\n"
    );
    // The package declares a command of this plugin, which is turned off here.
    let checked = "id = \"test:acts-checked\"\nversion = \"1.0.0\"\n".to_owned();
    let dir = stations_and(&[("orewyn_test_acts", &[manifest, checked])])
        .toggle("test:acts-checked", false);
    let temp = tempfile::tempdir().unwrap();
    let save = temp.path().join("world");
    let instance = start_in(&dir, &save).await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;
    set_experience(&save, 30, 1);

    let instance = start_in(&dir, &save).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let bob = joined(&instance, "Bob").await;
    open(&instance, &mut ann, "anvil", &["stick", "diamond 5"]).await;
    // Two inputs, the result and 27 main slots before the hotbar.
    put(&mut ann, 30, 2).await;
    ann.until(|p| p.screen().at(2).is_some()).await;
    (dir, temp, instance, ann, bob)
}

/// Types `names` while no tick runs, so that the next tick takes all of them in.
async fn type_in_one_tick(instance: &Instance, ann: &mut Player, names: &[&str]) {
    let stats = instance.kernel_stats();
    stats.pace().hold_at_multiple(1);
    let deadline = clock::now() + PATIENCE;
    while !stats.pace().is_held() {
        assert!(clock::now() < deadline, "the ticks did not stop");
        clock::sleep(Duration::from_millis(1)).await;
    }
    for name in names {
        type_name(ann, name).await;
    }
    // The edge answers a ping itself, after it has passed on what came before it.
    assert_eq!(ann.client.ping_in_play(1).await.unwrap(), Some(1));
    stats.pace().release();
}

async fn type_name(ann: &mut Player, name: &str) {
    let name = RenameItem {
        name: name.to_owned().try_into().unwrap(),
    };
    ann.client.send_packet(&name).await.unwrap();
}

/// What the result slot holds, as text.
fn offered(ann: &Player) -> String {
    let screen = ann.screen();
    format!("{:?} {:?}", screen.at(2), screen.components)
}

/// Ann takes the result and throws it out of the window; what Bob sees of the dropped item.
async fn seen_by_bob(ann: &mut Player, bob: &mut TestClient) -> String {
    let window = ann.window();
    ann.click(window, 2, 0, ContainerInput::Pickup).await;
    ann.until(|p| p.screen().cursor == some("blaze_rod", 1))
        .await;
    ann.click(window, -999, 0, ContainerInput::Pickup).await;
    for _ in 0..100 {
        bob.seen_for(Duration::from_millis(100)).await.unwrap();
        let mut shown = bob.entities().map(|e| format!("{:?}", e.metadata));
        if let Some(item) = shown.find(|m| m.contains("ItemStack")) {
            return item;
        }
    }
    panic!("Bob never saw the dropped item");
}

#[tokio::test]
async fn an_allowed_name_is_on_the_item_that_others_see() {
    let (_dir, _temp, instance, mut ann, mut bob) = at_an_anvil("see", "react = true").await;
    type_in_one_tick(&instance, &mut ann, &["R", "Ro", "Rod"]).await;
    let answered = |p: &Player, said: &[String]| {
        said.iter().any(|s| s == "rename Rod") && offered(p).contains("Rod")
    };
    let said = ann.until_said(answered).await;
    let renames: Vec<_> = said.iter().filter(|s| s.starts_with("rename ")).collect();
    // While the first question is out, the later names wait, and only the last one is asked.
    assert_eq!(
        renames,
        ["rename R", "rename Rod"],
        "one question at a time"
    );
    assert!(seen_by_bob(&mut ann, &mut bob).await.contains("Rod"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_refused_name_never_reaches_the_item() {
    let cancels = "sets = [\"cancel\"]";
    let (_dir, _temp, instance, mut ann, mut bob) = at_an_anvil("stop", cancels).await;
    type_name(&mut ann, "Rod").await;
    ann.stays(1000, |p| !offered(p).contains("Rod")).await;
    ann.until(|p| p.screen().at(2).is_some()).await;
    let item = seen_by_bob(&mut ann, &mut bob).await;
    assert!(!item.contains("Rod"), "{item}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_name_is_the_one_that_the_check_gives_and_none_when_it_crashes_or_stalls() {
    let decides = "closed = true\ndecide = { cancel = [\"cancel\"], name = [\"set\"] }";
    let (_dir, _temp, instance, mut ann, mut bob) = at_an_anvil("change", decides).await;
    type_name(&mut ann, "typed").await;
    ann.until(|p| offered(p).contains("ours")).await;
    // Far more failures than pause a plugin, which this one, `closed`, never is.
    for name in ["crash 1", "crash 2", "crash 3", "crash 4", "stall"] {
        type_name(&mut ann, name).await;
        // The refusal is told, and keeps the name that the anvil had.
        let refused = |p: &Player, said: &[String]| {
            said.iter().any(|s| s == UNCHECKED) && offered(p).contains("ours")
        };
        ann.until_said(refused).await;
        assert!(!offered(&ann).contains(name), "{name}: {}", offered(&ann));
    }
    let item = seen_by_bob(&mut ann, &mut bob).await;
    assert!(item.contains("ours"), "{item}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_moderator_of_one_handler_checks_names_too() {
    let manifest = "id = \"test:moderated\"\nversion = \"1.0.0\"\n";
    let dir = stations_and(&[("orewyn_test_moderated", &[manifest.to_owned()])]);
    let temp = tempfile::tempdir().unwrap();
    let save = temp.path().join("world");
    let instance = start_in(&dir, &save).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    open(&instance, &mut ann, "anvil", &["stick", "diamond 5"]).await;
    put(&mut ann, 30, 2).await;
    ann.until(|p| p.screen().at(2).is_some()).await;
    for (name, said) in [("bad", "No ItemName"), ("crash", UNCHECKED)] {
        type_name(&mut ann, name).await;
        ann.until_said(|_, heard| heard.iter().any(|s| s == said))
            .await;
        assert!(!offered(&ann).contains(name), "{}", offered(&ann));
    }
    type_name(&mut ann, "meh").await;
    ann.until(|p| offered(p).contains("***")).await;
    instance.shutdown().await;
}
