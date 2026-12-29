//! The teams of the instance: players see them, selectors find their members and friendly
//! fire follows them (`cargo xtask plugins` builds the plugin).

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use crate::common;
use crate::melee::{SURVIVAL, duel_on, fought, health};
use common::lists::run;
use common::rcon::Rcon;
use common::worlds::{join, message, seen, until};

async fn start(config: &str) -> (common::plugins::Dir, Instance) {
    let dir = common::packages::packages_of(&["orewyn_test_scoreboard"]);
    let instance = common::plugins::start(&dir, config).await;
    (dir, instance)
}

fn joined(names: &[&str]) -> Seen {
    let names = names.iter().map(|&n| n.to_owned()).collect();
    Seen::TeamJoined("team_red".into(), names)
}

#[tokio::test]
async fn a_team_is_shown_to_every_player_and_found_by_selectors() {
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let (_dir, instance) = start(rcon).await;
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;

    let shown = run(&mut ann, "muster").await;
    let added = |s: &Seen| {
        matches!(s, Seen::Team { name, prefix, color, .. }
            if name == "team_red" && prefix == "[Red] " && color.as_deref() == Some("Red"))
    };
    assert!(shown.iter().any(added), "{shown:?}");
    for wanted in [joined(&["Ann"]), joined(&["Bob"])] {
        assert!(shown.contains(&wanted), "{wanted:?}: {shown:?}");
    }

    // A player that joins later is shown the same.
    let (mut cat, _) = join(&instance, "Cat").await;
    let late = seen(&mut cat, 800).await;
    assert!(late.contains(&joined(&["Ann", "Bob"])), "{late:?}");

    assert_eq!(
        console.run("tag @a[team=red,name=Bob] add red").await,
        "Added tag 'red' to Bob"
    );
    assert_eq!(
        console.run("tag @a[team=] add none").await,
        "Added tag 'none' to Cat"
    );

    let report = r#"[("red", "red", false)] Some("red") ["Ann", "Bob"]"#;
    let said = run(&mut ann, "roster").await;
    assert!(said.contains(&message(report)), "{said:?}");

    seen(&mut bob, 300).await;
    seen(&mut cat, 300).await;
    run(&mut ann, "shout").await;
    let heard = seen(&mut bob, 500).await;
    assert!(heard.contains(&message("red only")), "{heard:?}");
    let other = seen(&mut cat, 500).await;
    assert!(!other.contains(&message("red only")), "{other:?}");

    // A team that a plugin shows Ann alone holds Bob until it goes.
    let mine = run(&mut ann, "mine").await;
    assert!(!mine.contains(&joined(&["Bob"])), "{mine:?}");
    let unmine = run(&mut ann, "unmine").await;
    assert!(unmine.contains(&joined(&["Bob"])), "{unmine:?}");

    let left = run(&mut ann, "leave").await;
    let gone = Seen::TeamLeft("team_red".into(), vec!["Bob".into()]);
    assert!(left.contains(&gone), "{left:?}");
    assert_eq!(
        console.run("tag @a[team=!red,name=Bob] add out").await,
        "Added tag 'out' to Bob"
    );

    let off = run(&mut ann, "disband").await;
    assert!(
        off.contains(&Seen::TeamRemoved("team_red".into())),
        "{off:?}"
    );
    assert_eq!(
        console.run("tag @a[team=red] add late").await,
        "No entity was found"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_team_that_a_plugin_writes_back_keeps_its_colours_and_styles() {
    let (_dir, instance) = start("").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    run(&mut ann, "muster").await;
    let texts = |seen: &[Seen]| {
        seen.iter().find_map(|s| match s {
            Seen::Team {
                name,
                prefix,
                suffix,
                ..
            } if name == "team_red" => Some((prefix.clone(), suffix.clone())),
            _ => None,
        })
    };
    let painted = texts(&run(&mut ann, "repaint").await).unwrap();
    assert!(
        painted.0.contains("gold") && painted.1.contains("aqua"),
        "{painted:?}"
    );
    let rewritten = texts(&run(&mut ann, "rewrite").await);
    assert_eq!(rewritten, Some(painted));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_team_without_friendly_fire_keeps_its_members_from_hurting_each_other() {
    let (_dir, instance) = start(SURVIVAL).await;
    let mut d = duel_on(instance, 64.0).await;
    run(&mut d.ann, "muster").await;
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    assert!(health(&fought(&mut d.bob).await).is_empty());

    run(&mut d.ann, "leave").await;
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    assert_eq!(health(&fought(&mut d.bob).await), [19.0]);
    d.instance.shutdown().await;
}

/// What the client sees up to the answer of `/mourners`.
async fn answered(client: &mut TestClient, answer: &Seen) -> Vec<Seen> {
    client.command("mourners").await.unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(client, read, |got| got.contains(answer)).await;
    assert!(got.contains(answer), "{got:?}");
    got
}

/// Kills Bob and says which of Ann, Bob and Cat read of it in the chat.
async fn mourners(clients: &mut [TestClient; 3], answer: &Seen) -> [bool; 3] {
    let [ann, bob, cat] = clients;
    bob.command("slay").await.unwrap();
    // Everyone that is told is told before Bob is, and before an answer that is asked later.
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let died = |got: &[Fought]| got.iter().any(|f| matches!(f, Fought::Died(_)));
    let got = until(bob, read, died).await;
    assert!(died(&got), "{got:?}");
    let bob_read = got.iter().any(|f| matches!(f, Fought::Translated(_)));
    let told = |got: Vec<Seen>| {
        let death = |s: &Seen| matches!(s, Seen::Message(m) if m.contains("death."));
        got.iter().any(death)
    };
    let read = [
        told(answered(ann, answer).await),
        bob_read,
        told(answered(cat, answer).await),
    ];
    bob.respawn().await.unwrap();
    let back = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Respawn { .. }));
    let seen = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(bob, seen, back).await;
    assert!(back(&got), "{got:?}");
    read
}

#[tokio::test]
async fn a_team_decides_who_reads_of_the_death_of_its_members() {
    let (_dir, instance) = start(SURVIVAL).await;
    let (ann, _) = join(&instance, "Ann").await;
    let (bob, _) = join(&instance, "Bob").await;
    let (cat, _) = join(&instance, "Cat").await;
    let mut clients = [ann, bob, cat];
    run(&mut clients[0], "muster").await;

    for (rule, name, read) in [
        ("always", "Everyone", [true, true, true]),
        ("never", "Nobody", [false, false, false]),
        ("own", "OwnTeam", [true, false, false]),
        ("others", "OtherTeams", [false, false, true]),
    ] {
        run(&mut clients[0], &format!("deaths {rule}")).await;
        let answer = message(&format!("red {name}"));
        answered(&mut clients[0], &answer).await;
        assert_eq!(mourners(&mut clients, &answer).await, read, "{rule}");
    }
    instance.shutdown().await;
}
