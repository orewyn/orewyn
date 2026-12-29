//! `host:scoreboard`: what a plugin puts on the scoreboard of the instance, players see and
//! selectors read (`cargo xtask plugins` builds the plugin).

mod holders;

use crate::common::clock::count_ticks;
use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, SeenScoreboard, TestClient};

use crate::common;
use crate::mobs_hurt::{config, spawned};
use common::building::{joined, providers};
use common::lists::run;
use common::rcon::Rcon;
use common::worlds::{join, message, others_until, seen, until};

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

    let shown = run(&mut ann, "setup").await;
    let sidebar = Seen::Scoreboard(SeenScoreboard::Display(1, "kills".into()));
    for wanted in [
        Seen::Scoreboard(SeenScoreboard::Objective("kills".into(), "Kills".into())),
        score("Ann", 3),
        sidebar.clone(),
    ] {
        assert!(shown.contains(&wanted), "{wanted:?}: {shown:?}");
    }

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
    let joined = seen(&mut bob, 800).await;
    assert!(joined.contains(&score("Ann", 3)), "{joined:?}");
    assert!(joined.contains(&sidebar), "{joined:?}");

    // The trigger counts once, and the reads answer with what the changes left.
    run(&mut ann, "use").await;
    let report = r#"Some(3) Some((5, false)) Some("kills") [("Ann", 3)] ["kills", "vote"]"#;
    let said = run(&mut ann, "report").await;
    assert!(said.contains(&message(report)), "{said:?}");

    // A sidebar of the player's own takes the slot until it is cleared.
    let own = run(&mut ann, "own").await;
    assert!(own.contains(&Seen::Sidebar("Mine".into())), "{own:?}");
    let back = run(&mut ann, "back").await;
    assert!(back.contains(&sidebar), "{back:?}");

    let dropped = run(&mut ann, "drop").await;
    assert!(
        dropped.contains(&Seen::Scoreboard(SeenScoreboard::ObjectiveRemoved(
            "kills".into()
        ))),
        "{dropped:?}"
    );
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
    run(&mut ann, "setup").await;

    let decorated = run(&mut ann, "decorate").await;
    for wanted in [
        SeenScoreboard::FormattedObjective("kills".into(), "Slain".into(), "blank".into()),
        SeenScoreboard::LookedScore(
            "kills".into(),
            "Ann".into(),
            3,
            "Queen Ann".into(),
            "fixed [gold]many".into(),
        ),
    ] {
        let wanted = Seen::Scoreboard(wanted);
        assert!(decorated.contains(&wanted), "{wanted:?}: {decorated:?}");
    }

    let report = concat!(
        r#"Some(("Slain", "playerKillCount", Some(Blank), true)) "#,
        r#"Some((Some("Queen Ann"), Some("many")))"#
    );
    let said = run(&mut ann, "looks").await;
    assert!(said.contains(&message(report)), "{said:?}");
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
    run(&mut ann, "setup").await;
    run(&mut ann, "muster").await;
    drop(ann);
    instance.shutdown().await;
    assert!(world.join("data/minecraft/scoreboard.dat").exists());

    let instance = start_saved(&dir, &world).await;
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    let (mut ann, _) = join(&instance, "Ann").await;
    let shown = seen(&mut ann, 800).await;
    let sidebar = Seen::Scoreboard(SeenScoreboard::Display(1, "kills".into()));
    let team = Seen::TeamJoined("team_red".into(), vec!["Ann".into(), "Bob".into()]);
    for wanted in [score("Ann", 3), sidebar, team] {
        assert!(shown.contains(&wanted), "{wanted:?}: {shown:?}");
    }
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
    let dir = common::packages::packages_of(&["orewyn_test_entities", "orewyn_test_scoreboard"]);
    let config = common::plugins::config(&dir, &config(None));
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat);
    let instance = instance.await.inspect(count_ticks).unwrap();
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setup");
    see(&mut ann, |s| s.contains(&score("Ann", 3))).await;

    // `kill` lets a mob die; `remove` discards it.
    for end in ["kill", "remove"] {
        instance.command("summon cow 3.5 63 0.5");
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
