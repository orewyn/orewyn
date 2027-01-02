//! The teams of the instance: players see them, selectors find their members and friendly
//! fire follows them (`cargo xtask plugins` builds the plugin).

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use crate::common;
use crate::melee::{SURVIVAL, duel_on, fought, health};
use common::answers::{seen_until, up_to_now};
use common::lists::run;
use common::rcon::Rcon;
use common::worlds::{join, message, until};

async fn start(config: &str) -> (common::plugins::Dir, Instance) {
    let dir = scene::add(common::packages::packages_of(&["orewyn_test_scoreboard"]));
    let instance = common::plugins::start(&dir, config).await;
    (dir, instance)
}

fn joined(names: &[&str]) -> Seen {
    let names = names.iter().map(|&n| n.to_owned()).collect();
    Seen::TeamJoined("team_red".into(), names)
}

/// Runs a command of the client and waits until it sees what `done` asks for.
async fn after(client: &mut TestClient, line: &str, done: impl Fn(&[Seen]) -> bool) -> Vec<Seen> {
    client.command(line).await.unwrap();
    seen_until(client, done).await
}

#[tokio::test]
async fn a_team_is_shown_to_every_player_and_found_by_selectors() {
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let (_dir, instance) = start(rcon).await;
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;

    let added = |s: &Seen| {
        matches!(s, Seen::Team { name, prefix, color, .. }
            if name == "team_red" && prefix == "[Red] " && color.as_deref() == Some("Red"))
    };
    let shown = |got: &[Seen]| {
        let members = [joined(&["Ann"]), joined(&["Bob"])];
        got.iter().any(added) && members.iter().all(|m| got.contains(m))
    };
    after(&mut ann, "muster", shown).await;

    // A player that joins later is shown the same.
    let (mut cat, _) = join(&instance, "Cat").await;
    let both = joined(&["Ann", "Bob"]);
    seen_until(&mut cat, |late| late.contains(&both)).await;

    assert_eq!(
        console.run("tag @a[team=red,name=Bob] add red").await,
        "Added tag 'red' to Bob"
    );
    assert_eq!(
        console.run("tag @a[team=] add none").await,
        "Added tag 'none' to Cat"
    );

    let report = r#"[("red", "red", false)] Some("red") ["Ann", "Bob"]"#;
    let roster = message(report);
    after(&mut ann, "roster", |said| said.contains(&roster)).await;

    let red = message("red only");
    ann.command("shout").await.unwrap();
    seen_until(&mut bob, |heard| heard.contains(&red)).await;
    let other = up_to_now(&instance, &mut cat).await;
    assert!(!other.contains(&red), "{other:?}");

    // A team that a plugin shows Ann alone holds Bob until it goes.
    let team = |s: &Seen| matches!(s, Seen::Team { .. } | Seen::TeamJoined(..));
    let mut mine = after(&mut ann, "mine", |got| got.iter().any(team)).await;
    mine.extend(up_to_now(&instance, &mut ann).await);
    assert!(!mine.contains(&joined(&["Bob"])), "{mine:?}");
    let back = joined(&["Bob"]);
    after(&mut ann, "unmine", |got| got.contains(&back)).await;

    let gone = Seen::TeamLeft("team_red".into(), vec!["Bob".into()]);
    after(&mut ann, "leave", |got| got.contains(&gone)).await;
    assert_eq!(
        console.run("tag @a[team=!red,name=Bob] add out").await,
        "Added tag 'out' to Bob"
    );

    let removed = Seen::TeamRemoved("team_red".into());
    after(&mut ann, "disband", |off| off.contains(&removed)).await;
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
    let bob = joined(&["Bob"]);
    after(&mut ann, "muster", |got| got.contains(&bob)).await;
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
    let changed = |got: &[Seen]| texts(got).is_some();
    let painted = texts(&after(&mut ann, "repaint", changed).await).unwrap();
    assert!(
        painted.0.contains("gold") && painted.1.contains("aqua"),
        "{painted:?}"
    );
    let rewritten = texts(&after(&mut ann, "rewrite", changed).await);
    assert_eq!(rewritten, Some(painted));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_team_without_friendly_fire_keeps_its_members_from_hurting_each_other() {
    let (_dir, instance) = start(SURVIVAL).await;
    let mut d = duel_on(instance, 64.0).await;
    let bob = joined(&["Bob"]);
    after(&mut d.ann, "muster", |got| got.contains(&bob)).await;
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    assert!(health(&fought(&mut d.bob).await).is_empty());

    let gone = Seen::TeamLeft("team_red".into(), vec!["Bob".into()]);
    after(&mut d.ann, "leave", |got| got.contains(&gone)).await;
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let got = until(&mut d.bob, read, |got| !health(got).is_empty()).await;
    assert_eq!(health(&got), [19.0]);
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
