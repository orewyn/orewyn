//! `host:scoreboard`: what a plugin puts on the scoreboard of the instance, players see and
//! selectors read (`cargo xtask plugins` builds the plugin).

mod holders;

use crate::common::clock;
use crate::common::clock::count_ticks;
use crate::common::scene;
use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, SeenScoreboard, TestClient};

use crate::common;
use crate::mobs_hurt::{config, spawned};
use common::building::{joined, providers};
use common::movement::PATIENCE;
use common::rcon::Rcon;
use common::worlds::{join, message, others_until, until};

fn score(holder: &str, value: i32) -> Seen {
    let score = SeenScoreboard::Score("kills".into(), holder.into(), value);
    Seen::Scoreboard(score)
}

#[tokio::test]
async fn a_plugin_scores_a_player_that_selectors_find_and_the_sidebar_shows() {
    let dir = common::packages::packages_of(&["orewyn_test_scoreboard"]);
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let instance = common::plugins::start(&dir, rcon).await;
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    let (mut ann, _) = join(&instance, "Ann").await;

    ann.command("setup").await.unwrap();
    let sidebar = Seen::Scoreboard(SeenScoreboard::Display(1, "kills".into()));
    let objective = SeenScoreboard::Objective("kills".into(), "Kills".into());
    let wanted = [
        Seen::Scoreboard(objective),
        score("Ann", 3),
        sidebar.clone(),
    ];
    see(&mut ann, |shown| wanted.iter().all(|w| shown.contains(w))).await;

    assert_eq!(
        console.run("tag @a[scores={kills=4..}] add found").await,
        "No entity was found"
    );
    assert_eq!(
        console.run("tag @a[scores={kills=3}] add found").await,
        "Added tag 'found' to Ann"
    );

    // A player that joins later is shown the same.
    let (mut bob, _) = join(&instance, "Bob").await;
    see(&mut bob, |joined| {
        joined.contains(&score("Ann", 3)) && joined.contains(&sidebar)
    })
    .await;

    // The trigger counts once, and the reads answer with what the changes left.
    ann.command("use").await.unwrap();
    // `use` says nothing: the vote that it leaves is there once a selector finds it.
    voted(&mut console).await;
    let report = r#"Some(3) Some((5, false)) Some("kills") [("Ann", 3)] ["kills", "vote"]"#;
    ann.command("report").await.unwrap();
    see(&mut ann, |said| said.contains(&message(report))).await;

    // A sidebar of the player's own takes the slot until it is cleared.
    ann.command("own").await.unwrap();
    see(&mut ann, |own| own.contains(&Seen::Sidebar("Mine".into()))).await;
    ann.command("back").await.unwrap();
    see(&mut ann, |back| back.contains(&sidebar)).await;

    ann.command("drop").await.unwrap();
    let removed = SeenScoreboard::ObjectiveRemoved("kills".into());
    let removed = Seen::Scoreboard(removed);
    see(&mut ann, |dropped| dropped.contains(&removed)).await;
    assert_eq!(
        console.run("tag @a[scores={kills=3}] add gone").await,
        "No entity was found"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_the_criterion_number_formats_and_display_name_of_scores() {
    let dir = common::packages::packages_of(&["orewyn_test_scoreboard"]);
    let instance = common::plugins::start(&dir, "").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.command("setup").await.unwrap();

    ann.command("decorate").await.unwrap();
    let wanted = [
        SeenScoreboard::FormattedObjective("kills".into(), "Slain".into(), "blank".into()),
        SeenScoreboard::LookedScore(
            "kills".into(),
            "Ann".into(),
            3,
            "Queen Ann".into(),
            "fixed [gold]many".into(),
        ),
    ]
    .map(Seen::Scoreboard);
    see(&mut ann, |got| wanted.iter().all(|w| got.contains(w))).await;

    let report = concat!(
        r#"Some(("Slain", "playerKillCount", Some(Blank), true)) "#,
        r#"Some((Some("Queen Ann"), Some("many")))"#
    );
    ann.command("looks").await.unwrap();
    see(&mut ann, |said| said.contains(&message(report))).await;
    instance.shutdown().await;
}

/// An instance that keeps its default world in `world`.
async fn start_saved(dir: &common::plugins::Dir, world: &Path) -> Instance {
    let path = world.display().to_string();
    let extra = format!(
        "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nstorage = \"vanilla:anvil\"\n\
         path = {path:?}\nspawn = [0.5, 63.0, 0.5]\n"
    );
    let config = common::plugins::config(dir, &extra);
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat);
    instance.await.inspect(count_ticks).unwrap()
}

#[tokio::test]
async fn the_scores_the_sidebar_and_the_teams_are_there_after_a_restart() {
    let dir = common::packages::packages_of(&["orewyn_test_scoreboard"]);
    let world = dir.path.join("world");
    let instance = start_saved(&dir, &world).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.command("setup").await.unwrap();
    ann.command("muster").await.unwrap();
    let team = Seen::TeamJoined("team_red".into(), vec!["Ann".into(), "Bob".into()]);
    let bob = Seen::TeamJoined("team_red".into(), vec!["Bob".into()]);
    see(&mut ann, |got| got.contains(&bob)).await;
    drop(ann);
    instance.shutdown().await;
    assert!(world.join("data/minecraft/scoreboard.dat").exists());

    let instance = start_saved(&dir, &world).await;
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    let (mut ann, _) = join(&instance, "Ann").await;
    let sidebar = Seen::Scoreboard(SeenScoreboard::Display(1, "kills".into()));
    let wanted = [score("Ann", 3), sidebar, team];
    see(&mut ann, |shown| wanted.iter().all(|w| shown.contains(w))).await;
    assert_eq!(
        console.run("tag @a[scores={kills=3}] add found").await,
        "Added tag 'found' to Ann"
    );
    assert_eq!(
        console.run("tag @a[team=red] add red").await,
        "Added tag 'red' to Ann"
    );
    instance.shutdown().await;
}

/// Waits until Ann's vote is the five that its trigger added.
async fn voted(console: &mut Rcon) {
    let deadline = clock::now() + PATIENCE;
    let line = "tag @a[scores={vote=5}] add voted";
    while console.run(line).await != "Added tag 'voted' to Ann" {
        assert!(clock::now() < deadline, "no vote");
    }
}

async fn see(client: &mut TestClient, done: impl Fn(&[Seen]) -> bool) -> Vec<Seen> {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(client, read, &done).await;
    assert!(done(&got), "{got:#?}");
    got
}

/// The holder of the first score of 7, which `mark` gives.
fn marked(seen: &[Seen]) -> Option<String> {
    seen.iter().find_map(|s| match s {
        Seen::Scoreboard(SeenScoreboard::Score(_, holder, 7)) => Some(holder.clone()),
        _ => None,
    })
}

#[tokio::test]
async fn the_scores_and_team_of_an_entity_end_when_it_dies_or_is_removed() {
    let dir = scene::add(common::packages::packages_of(&[
        "orewyn_test_entities",
        "orewyn_test_scoreboard",
    ]));
    let config = common::plugins::config(&dir, &config(None));
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat);
    let instance = instance.await.inspect(count_ticks).unwrap();
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setup");
    see(&mut ann, |s| s.contains(&score("Ann", 3))).await;

    // `kill` lets a mob die; `remove` discards it.
    for end in ["kill", "remove"] {
        scene::summon(&instance, "cow", [3.5, 63.0, 0.5], "");
        others_until(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
        instance.command("mark @e[type=cow]");
        let holder = marked(&see(&mut ann, |s| marked(s).is_some()).await).unwrap();
        instance.command(&format!("any {end} @e[type=cow]"));
        let left = Seen::TeamLeft("team_marked".into(), vec![holder.clone()]);
        let gone = Seen::Scoreboard(SeenScoreboard::ScoreRemoved("kills".into(), holder));
        see(&mut ann, |s| s.contains(&left) && s.contains(&gone)).await;
    }
    instance.shutdown().await;
}
