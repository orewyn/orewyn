//! `tellraw`, `title`, `playsound` and `stopsound`, as players and RCON see them.

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;

use super::commands::ann_and_bob;
use common::answers::{answered, seen_until, up_to_now};
use common::lists::{Lists, offline};
use common::rcon::{self, Rcon};
use common::worlds::{TWO_WORLDS, message};

/// Ann, who is an operator, Bob, and the console over RCON.
async fn started(name: &str) -> (Instance, TestClient, TestClient, Rcon, Lists) {
    let lists = Lists::new(name);
    let toml = offline(&lists, &format!("{TWO_WORLDS}{}", rcon::CONFIG));
    let instance = common::start(&(scene::line() + &toml)).await;
    let (ann, bob) = ann_and_bob(&instance).await;
    let console = rcon::logged_in(&instance).await;
    (instance, ann, bob, console, lists)
}

#[tokio::test]
async fn tellraw_sends_a_component_with_what_its_parts_inherit() {
    let (instance, _ann, mut bob, mut console, _lists) = started("tellraw").await;
    let line = r#"tellraw Bob ["",{text:"Hi ",color:"red",bold:true},{text:"there",click_event:{action:"run_command",command:"/me x"}},7]"#;
    assert_eq!(console.run(line).await, "");
    let got = format!("{:?}", up_to_now(&instance, &mut bob).await);
    assert!(got.contains("[red]*Hi *"), "{got}");
    assert!(got.contains("run_command"), "{got}");
    assert!(got.contains("there") && got.contains('7'), "{got}");
    // A JSON component is one too.
    console.run(r#"tellraw Bob {"text":"json"}"#).await;
    assert_eq!(up_to_now(&instance, &mut bob).await, [message("json")]);
    let bad = console.run("tellraw Bob {nbt:'x'}").await;
    assert_eq!(bad, "`nbt` components are not read yet");
    let bad = console.run("tellraw Bob {text:").await;
    assert_eq!(bad, "Invalid text component: {text:");
    assert_eq!(console.run("tellraw Cy hi").await, "No player was found");
    instance.shutdown().await;
}

#[tokio::test]
async fn title_shows_each_part_as_vanilla_sends_it() {
    let (instance, mut ann, mut bob, _console, _lists) = started("title").await;
    let said = answered(&mut ann, "title Bob times 1s 40 5t").await;
    assert_eq!(said, [message("Changed title display times for Bob")]);
    let said = answered(&mut ann, "title Bob subtitle below").await;
    assert_eq!(said, [message("Showing new subtitle for Bob")]);
    let said = answered(&mut ann, r#"title @a title {text:"Big",color:"gold"}"#).await;
    assert!(
        said.contains(&message("Showing new title for 2 players")),
        "{said:?}"
    );
    let title = Seen::Title {
        title: "[gold]Big".to_owned(),
        subtitle: "below".to_owned(),
        times: (20, 40, 5),
    };
    seen_until(&mut bob, |got| got.contains(&title)).await;
    answered(&mut ann, "title Bob actionbar low").await;
    let low = Seen::ActionBar("low".to_owned());
    seen_until(&mut bob, |got| got.contains(&low)).await;
    answered(&mut ann, "title Bob clear").await;
    seen_until(&mut bob, |got| got.contains(&Seen::TitlesCleared(false))).await;
    let said = answered(&mut ann, "title Bob reset").await;
    assert_eq!(said, [message("Reset title options for Bob")]);
    seen_until(&mut bob, |got| got.contains(&Seen::TitlesCleared(true))).await;
    instance.shutdown().await;
}

/// The name, place and volume of each sound played.
fn played(got: &[Seen]) -> Vec<(String, (f64, f64, f64), f32)> {
    let one = |s: &Seen| match s {
        Seen::PlayedSound {
            name, at, volume, ..
        } => Some((name.clone(), *at, *volume)),
        _ => None,
    };
    got.iter().filter_map(one).collect()
}

/// Waits for what `done` asks for, and returns it with what else has come by then.
async fn all_of(
    instance: &Instance,
    client: &mut TestClient,
    done: impl Fn(&[Seen]) -> bool,
) -> Vec<Seen> {
    let mut got = seen_until(client, done).await;
    got.extend(up_to_now(instance, client).await);
    got
}

#[tokio::test]
async fn playsound_reaches_who_hears_it_and_stopsound_stops_it() {
    let (instance, _ann, mut bob, mut console, _lists) = started("sounds").await;
    answered(&mut bob, "me is here").await;
    console.run("tp Bob 0.5 70 0.5").await;
    let moved = |s: &Seen| matches!(s, Seen::Teleport { .. });
    seen_until(&mut bob, |got| got.iter().any(moved)).await;
    let pling = "block.note_block.pling";
    let said = console
        .run(&format!("playsound {pling} master Bob 0.5 70 5.5"))
        .await;
    assert_eq!(said, format!("Played sound minecraft:{pling} to Bob"));
    let sound = |got: &[Seen]| !played(got).is_empty();
    let got = played(&all_of(&instance, &mut bob, sound).await);
    let name = format!("minecraft:{pling}");
    assert_eq!(got, [(name.clone(), (0.5, 70.0, 5.5), 1.0)]);
    let far = format!("playsound {pling} master Bob 100.5 70 0.5");
    assert_eq!(
        console.run(&far).await,
        "The sound is too far away to be heard"
    );
    // With a least volume, the same sound comes from 2 blocks towards its place.
    console.run(&format!("{far} 1 1 0.25")).await;
    let got = played(&all_of(&instance, &mut bob, sound).await);
    assert_eq!(got, [(name.clone(), (2.5, 70.0, 0.5), 0.25)]);
    let said = console.run(&format!("stopsound Bob * {pling}")).await;
    assert_eq!(said, format!("Stopped sound '{name}'"));
    let stopped = Seen::SoundStopped {
        name: Some(name),
        category: None,
    };
    let done = |got: &[Seen]| got.contains(&stopped);
    let got = all_of(&instance, &mut bob, done).await;
    assert_eq!(got, std::slice::from_ref(&stopped));
    let said = console.run("stopsound Bob music").await;
    assert_eq!(said, "Stopped all 'music' sounds");
    let bad = console.run("stopsound Bob loud").await;
    assert_eq!(bad, "Unknown sound source: loud");
    instance.shutdown().await;
}
