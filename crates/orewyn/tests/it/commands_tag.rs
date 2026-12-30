//! `tag` and the selector `tag=`, as players and RCON see them, also after a restart.

use crate::common::clock;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;

use crate::common;

use common::building::{joined, start, world};
use common::lists::{Lists, run};
use common::rcon::{self, Rcon};
use common::worlds::message;

/// An instance with a saved world, whose operator is Ann, and the console over RCON.
async fn started(lists: &Lists, saved: &Path) -> (Instance, Rcon) {
    let extra = format!(
        "{}{}{}",
        lists.toml(),
        world("creative", 0.5, Some(saved)),
        rcon::CONFIG
    );
    let instance = start(&extra, "stone").await;
    let console = rcon::logged_in(&instance).await;
    (instance, console)
}

/// Runs each line and checks its answer.
async fn answers(console: &mut Rcon, lines: &[(&str, &str)]) {
    for (line, answer) in lines {
        assert_eq!(console.run(line).await, *answer, "{line}");
    }
}

#[tokio::test]
async fn tags_mark_players_and_entities_and_are_saved_with_them() {
    let lists = Lists::new("tag");
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut console) = started(&lists, dir.path()).await;
    let mut ann = joined(&instance, "Ann").await;
    let _bob = joined(&instance, "Bob").await;
    console.run("summon pig 2 63 2").await;
    clock::sleep(Duration::from_millis(500)).await;
    answers(
        &mut console,
        &[
            ("tag @e[type=pig] add farm", "Added tag 'farm' to Pig"),
            ("tag Ann add farm", "Added tag 'farm' to Ann"),
            (
                "tag @e[tag=farm] add both",
                "Added tag 'both' to 2 entities",
            ),
            (
                "tag @e[tag=farm] add both",
                "Target either already has the tag or has too many tags",
            ),
            (
                "tag @e[tag=farm] list",
                "The 2 entities have 2 total tag(s): both, farm",
            ),
            // An empty tag means none at all, and `!` turns it around.
            ("tag @e[tag=] list", "Bob has no tags"),
            ("tag @a[tag=!,tag=!farm] list", "No entity was found"),
            ("tag @a[tag=!farm] list", "Bob has no tags"),
            ("tag Bob remove farm", "Target does not have this tag"),
            (
                "tag Ann add a,b",
                "Expected whitespace to end one argument, but found trailing data",
            ),
        ],
    )
    .await;
    let said = run(&mut ann, "tag @s list").await;
    assert!(
        said.contains(&message("Ann has 2 tag(s): both, farm")),
        "{said:?}"
    );
    let said = run(&mut ann, "tag @s remove both").await;
    assert!(
        said.contains(&message("Removed tag 'both' from Ann")),
        "{said:?}"
    );
    instance.shutdown().await;

    let (instance, mut console) = started(&lists, dir.path()).await;
    let _ann = joined(&instance, "Ann").await;
    clock::sleep(Duration::from_millis(500)).await;
    answers(
        &mut console,
        &[
            ("tag Ann list", "Ann has 1 tag(s): farm"),
            (
                "tag @e[type=pig,tag=both] list",
                "Pig has 2 tag(s): both, farm",
            ),
        ],
    )
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_summoned_entity_has_the_tags_of_its_data_at_once() {
    let lists = Lists::new("summon-tags");
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut console) = started(&lists, dir.path()).await;
    let _ann = joined(&instance, "Ann").await;
    console.run("summon pig 2 63 2 {Tags:[\"keeper\"]}").await;
    console
        .run("summon skeleton_horse 4 63 2 {SkeletonTrap:1b,Tags:[\"trap\"]}")
        .await;
    clock::sleep(Duration::from_millis(500)).await;
    answers(
        &mut console,
        &[
            ("tag @e[tag=keeper] list", "Pig has 1 tag(s): keeper"),
            ("tag @e[tag=trap] list", "Skeleton Horse has 1 tag(s): trap"),
            (
                "tag @e[tag=keeper] remove keeper",
                "Removed tag 'keeper' from Pig",
            ),
        ],
    )
    .await;
    instance.shutdown().await;

    // A removed tag does not come back from the data that the entity was summoned with.
    let (instance, mut console) = started(&lists, dir.path()).await;
    let _ann = joined(&instance, "Ann").await;
    clock::sleep(Duration::from_millis(500)).await;
    answers(
        &mut console,
        &[("tag @e[type=pig] list", "Pig has no tags")],
    )
    .await;
    instance.shutdown().await;
}
