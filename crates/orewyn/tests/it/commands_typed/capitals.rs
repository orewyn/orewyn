//! Words and choices with capitals, and the word `*`.

use crate::common::lists::run;
use crate::common::worlds::{join, message, seen};

use super::completions;
use crate::commands::with_commands;

#[tokio::test]
async fn a_client_completes_and_runs_words_and_choices_with_capitals() {
    let (_lists, _dir, instance) = with_commands("capitals").await;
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

#[tokio::test]
async fn a_client_completes_and_runs_the_word_star() {
    let (_lists, _dir, instance) = with_commands("star").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 400).await;
    assert_eq!(completions(&mut ann, "/kit reset ").await, ["*"]);
    assert_eq!(
        run(&mut ann, "kit reset *").await,
        [message("reset all kits")]
    );
    instance.shutdown().await;
}
