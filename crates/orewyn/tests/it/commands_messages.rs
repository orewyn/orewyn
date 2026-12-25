//! `tellraw`, `title`, `playsound` and `stopsound`, as players and RCON see them.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;

use common::lists::{Lists, run};
use common::rcon::Rcon;
use common::worlds::{TWO_WORLDS, join, message, seen};

/// Ann, who is an operator, Bob, and the console over RCON.
async fn started(name: &str) -> (Instance, TestClient, TestClient, Rcon, Lists) {
    let lists = Lists::new(name);
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let toml = format!("{}{TWO_WORLDS}{rcon}", lists.toml());
    let toml = format!("online-mode = false\n{toml}");
    let instance = common::start(&toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    (instance, ann, bob, console, lists)
}

#[tokio::test]
async fn tellraw_sends_a_component_with_what_its_parts_inherit() {
    let (instance, _ann, mut bob, mut console, _lists) = started("tellraw").await;
    let line = r#"tellraw Bob ["",{text:"Hi ",color:"red",bold:true},{text:"there",click_event:{action:"run_command",command:"/me x"}},7]"#;
    assert_eq!(console.run(line).await, "");
    let got = format!("{:?}", seen(&mut bob, 800).await);
    assert!(got.contains("[red]*Hi *"), "{got}");
    assert!(got.contains("run_command"), "{got}");
    assert!(got.contains("there") && got.contains('7'), "{got}");
    // A JSON component is one too.
    console.run(r#"tellraw Bob {"text":"json"}"#).await;
    assert_eq!(seen(&mut bob, 800).await, [message("json")]);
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
    let said = run(&mut ann, "title Bob times 1s 40 5t").await;
    assert_eq!(said, [message("Changed title display times for Bob")]);
    let said = run(&mut ann, "title Bob subtitle below").await;
    assert_eq!(said, [message("Showing new subtitle for Bob")]);
    let said = run(&mut ann, r#"title @a title {text:"Big",color:"gold"}"#).await;
    assert!(
        said.contains(&message("Showing new title for 2 players")),
        "{said:?}"
    );
    let title = Seen::Title {
        title: "[gold]Big".to_owned(),
        subtitle: "below".to_owned(),
        times: (20, 40, 5),
    };
    let got = seen(&mut bob, 800).await;
    assert!(got.contains(&title), "{got:?}");
    run(&mut ann, "title Bob actionbar low").await;
    let got = seen(&mut bob, 800).await;
    assert!(got.contains(&Seen::ActionBar("low".to_owned())), "{got:?}");
    run(&mut ann, "title Bob clear").await;
    assert!(
        seen(&mut bob, 800)
            .await
            .contains(&Seen::TitlesCleared(false))
    );
    let said = run(&mut ann, "title Bob reset").await;
    assert_eq!(said, [message("Reset title options for Bob")]);
    assert!(
        seen(&mut bob, 800)
            .await
            .contains(&Seen::TitlesCleared(true))
    );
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

#[tokio::test]
async fn playsound_reaches_who_hears_it_and_stopsound_stops_it() {
    let (instance, _ann, mut bob, mut console, _lists) = started("sounds").await;
    run(&mut bob, "me is here").await;
    console.run("tp Bob 0.5 70 0.5").await;
    seen(&mut bob, 800).await;
    let pling = "block.note_block.pling";
    let said = console
        .run(&format!("playsound {pling} master Bob 0.5 70 5.5"))
        .await;
    assert_eq!(said, format!("Played sound minecraft:{pling} to Bob"));
    let got = played(&seen(&mut bob, 800).await);
    let name = format!("minecraft:{pling}");
    assert_eq!(got, [(name.clone(), (0.5, 70.0, 5.5), 1.0)]);
    let far = format!("playsound {pling} master Bob 100.5 70 0.5");
    assert_eq!(
        console.run(&far).await,
        "The sound is too far away to be heard"
    );
    // With a least volume, the same sound comes from 2 blocks towards its place.
    console.run(&format!("{far} 1 1 0.25")).await;
    let got = played(&seen(&mut bob, 800).await);
    assert_eq!(got, [(name.clone(), (2.5, 70.0, 0.5), 0.25)]);
    let said = console.run(&format!("stopsound Bob * {pling}")).await;
    assert_eq!(said, format!("Stopped sound '{name}'"));
    let stopped = Seen::SoundStopped {
        name: Some(name),
        category: None,
    };
    assert_eq!(seen(&mut bob, 800).await, [stopped]);
    let said = console.run("stopsound Bob music").await;
    assert_eq!(said, "Stopped all 'music' sounds");
    let bad = console.run("stopsound Bob loud").await;
    assert_eq!(bad, "Unknown sound source: loud");
    instance.shutdown().await;
}
