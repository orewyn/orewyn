//! `host:scoreboard`: what a plugin puts on the scoreboard of the instance, players see and
//! selectors read (`cargo xtask plugins` builds the plugin).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::tools::testclient::{Seen, SeenScoreboard};

use crate::common;
use common::lists::run;
use common::rcon::Rcon;
use common::worlds::{join, message, seen};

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
