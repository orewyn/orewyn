//! Words and choices with capitals.

use crate::common::clients::only;
use crate::common::lists::{Lists, run};
use crate::common::plugins;
use crate::common::worlds::{TWO_WORLDS, join, message, seen};

use super::completions;

#[tokio::test]
async fn a_client_completes_and_runs_words_and_choices_with_capitals() {
    let lists = Lists::new("capitals");
    let toml = format!("{}{TWO_WORLDS}", lists.toml());
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 400).await;
    assert_eq!(
        completions(&mut ann, "/kit modify red f").await,
        ["friendlyFire"]
    );
    assert_eq!(
        completions(&mut ann, "/kit modify red nametagVisibility h").await,
        ["hideForOwnTeam"]
    );
    for line in [
        "kit modify red friendlyFire true",
        "kit modify red nametagVisibility hideForOwnTeam",
    ] {
        let said = line.trim_start_matches("kit modify ");
        assert_eq!(run(&mut ann, line).await, [message(said)], "{line}");
    }
    instance.shutdown().await;
}
